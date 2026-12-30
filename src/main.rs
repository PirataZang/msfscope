#![forbid(unsafe_code)]

use std::io::{self, IsTerminal, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use msfscope::app::App;
use msfscope::msf::rpc;
use msfscope::{ui, util};
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers, MouseButton,
    MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};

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
        app.tick_rpc();
        if let Some(cmds) = app.launch.take() {
            // sai da TUI, entrega o terminal ao console do daemon e volta ao destacar
            match ensure_client(&mut app) {
                Ok(client) => {
                    // só uma sessão interativa deve virar background ao destacar
                    let bg = cmds.len() == 1 && cmds[0].starts_with("sessions -i");
                    if let Err(e) = run_rpc_console(&client, &cmds, bg) {
                        app.say(format!("console RPC: {e}"));
                    }
                }
                Err(e) => app.say(format!("msfrpcd: {e}")),
            }
            term = ratatui::init();
            let _ = execute!(io::stdout(), EnableMouseCapture);
            continue;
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
        if !event::poll(Duration::from_millis(200))? {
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

/// Garante um cliente do msfrpcd. Se ainda não há, restaura o terminal, avisa e conecta
/// (pode subir o daemon). Bloqueia de propósito: já estamos saindo da TUI pro console.
fn ensure_client(app: &mut App) -> io::Result<Arc<rpc::Client>> {
    if let Some(c) = app.client.clone() {
        return Ok(c);
    }
    restore()?;
    println!("Conectando ao msfrpcd (pode subir o daemon, aguarde)…");
    let _ = io::stdout().flush();
    let c = Arc::new(rpc::Client::connect_or_start()?);
    app.client = Some(Arc::clone(&c));
    Ok(c)
}

/// Suspende a TUI e abre um console do daemon (a mesma instância viva do framework).
/// Escreve os comandos iniciais, faz a ponte terminal↔console e volta à TUI quando o
/// usuário destaca com Ctrl+]. `detach_bg` manda `background` antes de sair (sessões).
///
/// ponytail: o poll de `console.read` é fixo em 120ms; vira knob se a saída picotar.
fn run_rpc_console(client: &Arc<rpc::Client>, cmds: &[String], detach_bg: bool) -> io::Result<()> {
    restore()?;
    let id = client.console_create()?;
    if !cmds.is_empty() {
        client.console_write(&id, &(cmds.join("\n") + "\n"))?;
    }
    print!("\r\n[msfscope] console do msfrpcd — Ctrl+] destaca e volta à interface\r\n\r\n");
    let _ = io::stdout().flush();

    // Thread de saída: lê o console e imprime. Em modo raw, `\n` precisa de `\r\n`.
    let stop = Arc::new(AtomicBool::new(false));
    let reader = {
        let client = Arc::clone(client);
        let stop = Arc::clone(&stop);
        let id = id.clone();
        std::thread::spawn(move || {
            let mut out = io::stdout();
            let mut last_prompt = String::new();
            while !stop.load(Ordering::Relaxed) {
                match client.console_read(&id) {
                    Ok((data, prompt, busy)) => {
                        if !data.is_empty() {
                            let _ = out.write_all(data.replace('\n', "\r\n").as_bytes());
                            let _ = out.flush();
                            last_prompt.clear(); // saída nova: deixa reimprimir o prompt
                        } else if !busy && !prompt.is_empty() && prompt != last_prompt {
                            let _ = out.write_all(prompt.as_bytes());
                            let _ = out.flush();
                            last_prompt = prompt;
                        }
                    }
                    Err(_) => break,
                }
                std::thread::sleep(Duration::from_millis(120));
            }
        })
    };

    enable_raw_mode()?;
    loop {
        if event::poll(Duration::from_millis(100))?
            && let Event::Key(k) = event::read()?
        {
            if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char(']') {
                break;
            }
            if let Some(bytes) = key_to_bytes(&k) {
                let _ = client.console_write(&id, &bytes);
            }
        }
    }
    disable_raw_mode()?;
    stop.store(true, Ordering::Relaxed);
    let _ = reader.join();

    if detach_bg {
        let _ = client.console_write(&id, "background\n");
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = client.console_destroy(&id);
    Ok(())
}

/// Traduz uma tecla em bytes pro console. Cobre o uso comum (digitar, Enter, Ctrl+C,
/// Backspace, Tab, Esc); setas/histórico ficam de fora (o console RPC não dá completion).
fn key_to_bytes(k: &event::KeyEvent) -> Option<String> {
    let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
    match k.code {
        KeyCode::Char(c) if ctrl => {
            // Ctrl+letra vira o byte de controle correspondente (Ctrl+C = 0x03).
            let b = (c.to_ascii_uppercase() as u8).wrapping_sub(b'@');
            Some((b as char).to_string())
        }
        KeyCode::Char(c) => Some(c.to_string()),
        KeyCode::Enter => Some("\n".into()),
        KeyCode::Backspace => Some("\x7f".into()),
        KeyCode::Tab => Some("\t".into()),
        KeyCode::Esc => Some("\x1b".into()),
        _ => None,
    }
}

fn restore() -> io::Result<()> {
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    Ok(())
}
