#![forbid(unsafe_code)]

use std::io::{self, IsTerminal, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

use msfscope::app::App;
use msfscope::{ui, util};
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, MouseButton, MouseEventKind,
};
use ratatui::crossterm::execute;

const HELP: &str = "msfscope — TUI para buscar, explicar e preparar módulos do Metasploit

USO:
  msfscope            abre a interface
  msfscope --version  mostra a versão
  msfscope --help     mostra esta ajuda

Lê o catálogo de módulos de ~/.msf4/store/modules_metadata.json (gerado pelo
Metasploit). Use apenas em sistemas seus ou com autorização por escrito.";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            println!("msfscope {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("--help" | "-h") => {
            println!("{HELP}");
            return;
        }
        Some(other) => {
            eprintln!("Opção desconhecida: {other}\n\n{HELP}");
            std::process::exit(2);
        }
        None => {}
    }

    survive_interrupts();
    if let Err(e) = run() {
        eprintln!("msfscope: {e}");
        std::process::exit(1);
    }
}

/// Enquanto o msfconsole roda (fora do modo raw), o Ctrl+C vira SIGINT e, no padrão,
/// mataria o msfscope junto. Registrar um sinalizador troca esse padrão por só marcar
/// um flag: o msfscope sobrevive e o msfconsole trata o próprio Ctrl+C. No modo raw da
/// TUI o Ctrl+C é tecla, não sinal, então isto não interfere na interface.
#[cfg(unix)]
fn survive_interrupts() {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    let flag = Arc::new(AtomicBool::new(false));
    for sig in [signal_hook::consts::SIGINT, signal_hook::consts::SIGQUIT] {
        let _ = signal_hook::flag::register(sig, Arc::clone(&flag));
    }
}

#[cfg(not(unix))]
fn survive_interrupts() {}

fn load_cache() -> String {
    util::cache_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

fn run() -> io::Result<()> {
    if !io::stdout().is_terminal() {
        eprintln!("msfscope precisa de um terminal interativo.");
        std::process::exit(1);
    }

    let mut app = App::new(&load_cache(), msfscope::msf::favorites::favorites_dir());

    // restaura o terminal mesmo em pânico
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = restore();
        hook(info);
    }));

    let mut term = ratatui::init();
    let _ = execute!(io::stdout(), EnableMouseCapture);

    let res = loop {
        if let Some(cmds) = app.launch.take() {
            // sai da TUI, entrega o terminal ao msfconsole e volta quando ele fecha
            if let Err(e) = run_console(&cmds) {
                app.say(format!("msfconsole: {e}"));
            }
            term = ratatui::init();
            let _ = execute!(io::stdout(), EnableMouseCapture);
            continue;
        }
        if let Some(argv) = app.launch_venomscope.take() {
            // entrega o terminal ao venomscope com o payload já montado
            if let Err(e) = run_venomscope(&argv) {
                app.say(format!(
                    "venomscope: {e} (instale com: cargo install --path ../venomscope)"
                ));
            }
            term = ratatui::init();
            let _ = execute!(io::stdout(), EnableMouseCapture);
            continue;
        }
        // Operação: se o msfconsole embutido saiu, fecha a tela e volta ao Início.
        if app.op.as_mut().is_some_and(|op| op.finished()) {
            app.close_op();
        }
        if let Err(e) = term.draw(|f| ui::draw(f, &mut app)) {
            break Err(e);
        }
        if let Some(text) = app.clip.take() {
            app.say(if copy(&text) {
                "Copiado"
            } else {
                "Enviado ao terminal para copiar (se ele aceitar OSC 52)"
            });
            continue;
        }
        // Com a Operação aberta, redesenha rápido pra saída do console fluir sem tecla.
        let espera = if app.op.is_some() { 30 } else { 200 };
        if !event::poll(Duration::from_millis(espera))? {
            app.tick = app.tick.wrapping_add(1);
            continue;
        }
        match event::read()? {
            Event::Key(k) if k.kind == event::KeyEventKind::Press => app.on_key(k),
            Event::Mouse(m) => handle_mouse(&mut app, m),
            Event::Resize(_, _) => {}
            _ => {}
        }
        if app.should_quit {
            break Ok(());
        }
    };

    restore()?;
    res
}

fn handle_mouse(app: &mut App, m: event::MouseEvent) {
    // Na Operação, o scroll do mouse rola o console embutido.
    if let Some(op) = app.op.as_mut() {
        match m.kind {
            MouseEventKind::ScrollUp => op.rolar(true),
            MouseEventKind::ScrollDown => op.rolar(false),
            _ => {}
        }
        return;
    }
    match m.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            if let Some((_, hit)) = app
                .hits
                .iter()
                .rev()
                .find(|(r, _)| {
                    m.column >= r.x
                        && m.column < r.x + r.width
                        && m.row >= r.y
                        && m.row < r.y + r.height
                })
                .map(|(r, h)| (*r, *h))
            {
                app.on_hit(hit);
            }
        }
        MouseEventKind::ScrollDown => app.wheel(1),
        MouseEventKind::ScrollUp => app.wheel(-1),
        _ => {}
    }
}

/// Põe `text` na área de transferência pelo programa do sistema. Sem nenhum,
/// pede ao próprio terminal (OSC 52) e devolve false: não há confirmação.
fn copy(text: &str) -> bool {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let tools: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["-ib"]),
        ("pbcopy", &[]),
    ];
    for (cmd, args) in tools.iter().skip(usize::from(!wayland)) {
        let child = Command::new(cmd)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else { continue };
        let sent = child
            .stdin
            .take()
            .is_some_and(|mut i| i.write_all(text.as_bytes()).is_ok());
        if sent && child.wait().is_ok_and(|s| s.success()) {
            return true;
        }
    }
    let mut out = io::stdout();
    let _ = write!(out, "\x1b]52;c;{}\x07", util::base64(text.as_bytes()));
    let _ = out.flush();
    false
}

/// Suspende a TUI e abre um msfconsole de verdade. Com comandos, passa um `.rc` com
/// `use/set/run`; sem comandos, abre o console pelado. Volta à TUI quando o usuário sai.
fn run_console(cmds: &[String]) -> io::Result<()> {
    restore()?;
    let mut cmd = Command::new("msfconsole");
    cmd.arg("-q");
    let rc = if cmds.is_empty() {
        None
    } else {
        let mut p = std::env::temp_dir();
        p.push(format!("msfscope-{}.rc", std::process::id()));
        std::fs::write(&p, cmds.join("\n") + "\n")?;
        cmd.arg("-r").arg(&p);
        Some(p)
    };
    let status = cmd.status();
    if let Some(p) = rc {
        let _ = std::fs::remove_file(p);
    }
    status.map(|_| ())
}

fn run_venomscope(argv: &[String]) -> io::Result<()> {
    restore()?;
    Command::new("venomscope").args(argv).status().map(|_| ())
}

fn restore() -> io::Result<()> {
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    Ok(())
}
