//! Desenho da tela de Operação: os comandos do contexto atual em cima (vindos do
//! `help` vivo, com busca e categorias), os campos do comando escolhido embaixo, e o
//! `msfconsole` vivo (PTY, via tui-term) à direita.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use tui_term::widget::PseudoTerminal;

use crate::app::App;
use crate::op::Panel;
use crate::ui::canvas::{Canvas, scroll_offset};
use crate::ui::theme::Ink;
use crate::util::truncate;

/// Insere a barra do cursor `▏` na posição `cur` (em chars) do texto.
fn com_cursor(s: &str, cur: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    let cur = cur.min(chars.len());
    let esq: String = chars[..cur].iter().collect();
    let dir: String = chars[cur..].iter().collect();
    format!("{esq}▏{dir}")
}

pub fn draw(f: &mut Frame, app: &mut App) {
    if let Some(op) = app.op.as_mut() {
        op.sync_ctx();
        op.poll_help();
        op.aplicar_scroll();
    }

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

    // Overlay de ajuda (`?`), por cima de tudo.
    if app.op.as_ref().is_some_and(|op| op.mostrar_ajuda) {
        let mut c = Canvas { buf: f.buffer_mut(), t: app.theme, hits: Vec::new() };
        ajuda_overlay(&mut c, app.op.as_ref().unwrap());
        c.finish();
    }
}

fn ajuda_overlay(c: &mut Canvas, op: &crate::op::Op) {
    let a = c.area();
    let w = a.width.saturating_sub(8).clamp(20, 84).min(a.width);
    let h = a.height.saturating_sub(4).max(6).min(a.height);
    let r = Rect::new(
        a.x + a.width.saturating_sub(w) / 2,
        a.y + a.height.saturating_sub(h) / 2,
        w,
        h,
    );
    c.fill(r, Ink::Bg);
    let nome = op.atual().map(|cmd| cmd.nome.as_str()).unwrap_or("");
    let inner = c.pane(r, &format!("ajuda · {nome}"), "", true, "qualquer tecla fecha");
    if inner.width == 0 {
        return;
    }
    let texto = op.atual().map(|cmd| cmd.ajuda.as_str()).unwrap_or("");
    if texto.is_empty() {
        // sem `-h` buscado: mostra a descrição curta do help, se houver
        let dica = op.atual().map(|cmd| cmd.dica.as_str()).unwrap_or("");
        let msg = if dica.is_empty() { "carregando…" } else { dica };
        c.put(inner.x, inner.y, &truncate(msg, inner.width as usize), Ink::Dim, false);
        return;
    }
    for (i, linha) in texto.lines().enumerate() {
        if i as u16 >= inner.height {
            break;
        }
        c.put(inner.x, inner.y + i as u16, &truncate(linha, inner.width as usize), Ink::Fg, false);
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
        if op.focus == Panel::Console { "terminal vivo" } else { "Tab foca" },
        op.focus == Panel::Console,
        "PgUp/PgDn rola",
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

/// Linha de exibição do painel de comandos: cabeçalho de categoria ou um comando.
enum Linha<'a> {
    Cat(&'a str),
    Cmd(usize, &'a crate::op::Cmd), // posição em `view`, comando
}

/// Painel de cima: comandos do contexto, agrupados por categoria, com busca.
fn comandos(c: &mut Canvas, op: &crate::op::Op, r: Rect) {
    let on = op.focus == Panel::Comandos;
    let info = if op.view.len() == op.cmds.len() {
        format!("{}", op.cmds.len())
    } else {
        format!("{}/{}", op.view.len(), op.cmds.len())
    };
    let inner = c.pane(r, &format!("Comandos · {}", op.ctx.label()), &info, on, "/ busca · ⇧R envia");
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    // linha de busca (quando digitando ou com filtro ativo)
    let mut y0 = inner.y;
    let mut lista_h = inner.height;
    if op.searching || !op.search.is_empty() {
        let texto = if op.searching {
            com_cursor(&op.search, op.search_cur)
        } else {
            op.search.clone()
        };
        c.put(inner.x, y0, "buscar:", Ink::Sec, false);
        c.put(
            inner.x + 8,
            y0,
            &truncate(&texto, inner.width.saturating_sub(8) as usize),
            Ink::Acc,
            false,
        );
        y0 += 1;
        lista_h = lista_h.saturating_sub(1);
    }

    // monta as linhas de exibição (categorias + comandos) e acha onde está a seleção
    let mut linhas: Vec<Linha> = Vec::new();
    let mut sel_disp = 0usize;
    let mut last = "";
    for (vp, &ci) in op.view.iter().enumerate() {
        let cmd = &op.cmds[ci];
        if cmd.cat.as_str() != last {
            linhas.push(Linha::Cat(&cmd.cat));
            last = &cmd.cat;
        }
        if vp == op.sel {
            sel_disp = linhas.len();
        }
        linhas.push(Linha::Cmd(vp, cmd));
    }

    let h = lista_h as usize;
    let off = scroll_offset(0, sel_disp, h, linhas.len());
    for (i, linha) in linhas.iter().skip(off).take(h).enumerate() {
        let y = y0 + i as u16;
        match linha {
            Linha::Cat(cat) => {
                c.put(inner.x, y, &truncate(&format!("── {cat}"), inner.width as usize), Ink::Sec, false);
            }
            Linha::Cmd(vp, cmd) => {
                let sel = on && *vp == op.sel;
                if sel {
                    c.selected(Rect::new(inner.x, y, inner.width, 1), true);
                }
                c.put(inner.x + 1, y, &truncate(&cmd.nome, 20), Ink::Fg, sel);
                c.put(
                    inner.x + 22,
                    y,
                    &truncate(&cmd.dica, inner.width.saturating_sub(22) as usize),
                    Ink::Dim,
                    false,
                );
            }
        }
    }
}

/// Painel de baixo: os campos do comando escolhido, a linha montada e o enviar.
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
    let cur_idx = op.atual_idx();

    if cmd.args.is_empty() {
        c.put(inner.x, inner.y, "sem argumentos", Ink::Dim, false);
    }

    // rótulo ocupa a maior parte; o valor/estado fica numa coluna à direita
    let col = inner.x + inner.width.saturating_sub(15);
    for (i, a) in cmd.args.iter().enumerate() {
        let y = inner.y + i as u16;
        if y >= inner.y + inner.height.saturating_sub(2) {
            break;
        }
        let sel = on && i == op.arg_sel;
        if sel {
            c.selected(Rect::new(inner.x, y, inner.width, 1), true);
        }
        let rotulo = if a.flag.is_empty() {
            a.label.clone()
        } else {
            format!("{}  {}", a.flag, a.label)
        };
        c.put(inner.x, y, &truncate(&rotulo, (col - inner.x) as usize), Ink::Fg, sel);

        let editando = matches!(op.editing.as_ref(), Some(e) if Some(e.cmd) == cur_idx && e.arg == i);
        match a.kind {
            ArgKind::Flag => {
                let (txt, ink) = if a.ligada() { ("[x] ligado", Ink::Ok) } else { ("[ ] desligado", Ink::Dim) };
                c.put(col, y, txt, ink, false);
            }
            _ => {
                let val = if editando {
                    op.editing.as_ref().map_or(String::new(), |e| com_cursor(&e.buf, e.cur))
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
        Panel::Console => "Tab foco · PgUp/PgDn ou scroll rola · Ctrl+C/Esc vão pro msf · Ctrl+D encerra",
        Panel::Comandos => "Tab foco · ↑↓ move · / busca · ? ajuda · Enter campos · ⇧R envia · Ctrl+D encerra",
        Panel::Args => "Tab foco · ↑↓ move · ? ajuda · Enter edita/liga · ⇧R envia · Ctrl+D encerra",
    };
    c.put(1, y, &truncate(hint, a.width as usize - 2), Ink::Dim, false);
}
