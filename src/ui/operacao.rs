//! Desenho da tela de Operação: os comandos do contexto atual em cima, os args do
//! comando escolhido embaixo, e o `msfconsole` vivo (PTY, via tui-term) à direita.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use tui_term::widget::PseudoTerminal;

use crate::app::App;
use crate::op::Panel;
use crate::ui::canvas::Canvas;
use crate::ui::theme::Ink;
use crate::util::truncate;

pub fn draw(f: &mut Frame, app: &mut App) {
    // o contexto (msf/meterpreter/shell) vem do prompt vivo
    if let Some(op) = app.op.as_mut() {
        op.sync_ctx();
    }

    // Área do console, calculada enquanto desenhamos a moldura; preenchida depois
    // que o empréstimo do Canvas termina (o widget do PTY precisa do buffer).
    let console = {
        let mut c = Canvas {
            buf: f.buffer_mut(),
            t: app.theme,
            hits: Vec::new(),
        };
        let a = c.area();
        c.fill(a, Ink::Bg);
        let console = painel(&mut c, app, a);
        c.finish();
        app.hits = c.hits;
        console
    };

    if console.width == 0 || console.height == 0 {
        return;
    }
    if let Some(op) = app.op.as_mut() {
        op.resize(console.height, console.width);
        let guard = op.lock();
        let screen = guard.screen();
        PseudoTerminal::new(screen).render(console, f.buffer_mut());
    }
}

fn painel(c: &mut Canvas, app: &App, a: Rect) -> Rect {
    let Some(op) = app.op.as_ref() else {
        return Rect::new(0, 0, 0, 0);
    };

    cabecalho(c, op, a.width);
    rodape(c, op, a);

    let top = 2;
    let content_h = a.height.saturating_sub(top + 1);
    let lw = (a.width * 46 / 100).clamp(40, a.width.saturating_sub(24));
    let left = Rect::new(0, top, lw, content_h);
    let right = Rect::new(lw, top, a.width - lw, content_h);

    let cmd_h = (left.height * 60 / 100).max(5);
    let cmds_r = Rect::new(left.x, left.y, left.width, cmd_h);
    let args_r = Rect::new(left.x, left.y + cmd_h, left.width, left.height - cmd_h);

    comandos(c, op, cmds_r);
    args(c, op, args_r);

    c.pane(
        right,
        "Console",
        if op.focus == Panel::Console {
            "terminal vivo"
        } else {
            "Tab foca"
        },
        op.focus == Panel::Console,
        "",
    )
}

fn cabecalho(c: &mut Canvas, op: &crate::op::Op, w: u16) {
    c.put(1, 0, "msfscope · Operação", Ink::Acc, true);
    c.right(w - 1, 0, &format!(" contexto: {} ", op.ctx.label()), Ink::Hi, false);
    let mut linha = op.module.clone();
    if let Some(t) = &op.target {
        linha.push_str(&format!("  →  {t}"));
    }
    if let Some(p) = &op.payload {
        linha.push_str(&format!("   ·   payload {p}"));
    }
    c.put(1, 1, &truncate(&linha, w as usize - 2), Ink::Fg, false);
}

/// Painel de cima: os comandos do contexto (o que o `help` mostraria).
fn comandos(c: &mut Canvas, op: &crate::op::Op, r: Rect) {
    let on = op.focus == Panel::Comandos;
    let titulo = format!("Comandos · {}", op.ctx.label());
    let inner = c.pane(r, &titulo, "Enter vai pros args", on, "↑↓ move · ⇧R envia");
    if inner.width == 0 {
        return;
    }
    for (i, cmd) in op.cmds.iter().enumerate() {
        let y = inner.y + i as u16;
        if y >= inner.y + inner.height {
            break;
        }
        let sel = i == op.cmd_sel;
        let row = Rect::new(inner.x, y, inner.width, 1);
        if sel && on {
            c.selected(row, true);
        }
        c.put(inner.x, y, &truncate(cmd.nome, 18), Ink::Fg, sel);
        c.put(
            inner.x + 19,
            y,
            &truncate(cmd.dica, inner.width.saturating_sub(19) as usize),
            Ink::Dim,
            false,
        );
    }
}

/// Painel de baixo: os campos do comando escolhido (como o formulário do Usar),
/// a linha montada e o enviar.
fn args(c: &mut Canvas, op: &crate::op::Op, r: Rect) {
    use crate::op::ArgKind;
    let on = op.focus == Panel::Args;
    let inner = c.pane(r, "Campos", "Enter edita/liga · ⇧R envia", on, "↑↓ move");
    if inner.width == 0 {
        return;
    }
    let Some(cmd) = op.atual() else {
        return;
    };

    if cmd.args.is_empty() {
        c.put(inner.x, inner.y, "sem argumentos", Ink::Dim, false);
    }

    // uma linha por campo: rótulo à esquerda, valor/estado à direita
    let col = inner.x + (inner.width / 2).min(18);
    for (i, a) in cmd.args.iter().enumerate() {
        let y = inner.y + i as u16;
        if y >= inner.y + inner.height.saturating_sub(2) {
            break;
        }
        let sel = on && i == op.arg_sel;
        let row = Rect::new(inner.x, y, inner.width, 1);
        if sel {
            c.selected(row, true);
        }
        c.put(inner.x, y, &truncate(a.label, (col - inner.x) as usize), Ink::Fg, sel);

        let editando = matches!(op.editing.as_ref(), Some(e) if e.cmd == op.cmd_sel && e.arg == i);
        match a.kind {
            ArgKind::Flag => {
                let (txt, ink) = if a.ligada() {
                    ("[x] ligado", Ink::Ok)
                } else {
                    ("[ ] desligado", Ink::Dim)
                };
                c.put(col, y, txt, ink, false);
            }
            _ => {
                let val = if editando {
                    format!("{}▏", op.editing.as_ref().map(|e| e.buf.as_str()).unwrap_or(""))
                } else if a.value.is_empty() {
                    "—".to_string()
                } else {
                    a.value.clone()
                };
                let ink = if editando {
                    Ink::Acc
                } else if a.value.is_empty() {
                    Ink::Dim
                } else {
                    Ink::Hi
                };
                c.put(col, y, &truncate(&val, inner.width.saturating_sub(col - inner.x) as usize), ink, false);
            }
        }
    }

    // linha montada + enviar, no rodapé do painel
    if inner.height >= 2 {
        let y = inner.y + inner.height - 1;
        c.put(inner.x, y, "→", Ink::Acc, false);
        c.put(
            inner.x + 2,
            y,
            &truncate(&cmd.linha(), inner.width.saturating_sub(10) as usize),
            Ink::Ok,
            false,
        );
        c.right(inner.x + inner.width, y, "[ ⇧R ]", Ink::Acc, true);
    }
}

fn rodape(c: &mut Canvas, op: &crate::op::Op, a: Rect) {
    let y = a.height - 1;
    let hint = match op.focus {
        Panel::Console => "Tab foco · Esc sai do console · Ctrl+C vai pro msf · Ctrl+D encerra",
        Panel::Comandos => "Tab foco · ↑↓ move · Enter vai pros campos · ⇧R envia · Esc volta · Ctrl+D encerra",
        Panel::Args => "Tab foco · ↑↓ move · Enter edita/liga · ⇧R envia · Esc volta · Ctrl+D encerra",
    };
    c.put(1, y, &truncate(hint, a.width as usize - 2), Ink::Dim, false);
}
