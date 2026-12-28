#![forbid(unsafe_code)]

use std::io::{self, IsTerminal};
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

    if let Err(e) = run() {
        eprintln!("msfscope: {e}");
        std::process::exit(1);
    }
}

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
        if let Err(e) = term.draw(|f| ui::draw(f, &mut app)) {
            break Err(e);
        }
        if !event::poll(Duration::from_millis(200))? {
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
        MouseEventKind::ScrollDown => app.detail_scroll = app.detail_scroll.saturating_add(1),
        MouseEventKind::ScrollUp => app.detail_scroll = app.detail_scroll.saturating_sub(1),
        _ => {}
    }
}

fn restore() -> io::Result<()> {
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    Ok(())
}
