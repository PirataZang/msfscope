//! Janelas por cima da tela: filtros, ações, ir para, ajuda e workspaces.

use ratatui::layout::Rect;

use super::canvas::{Canvas, scroll_offset};
use super::theme::Ink;
use super::{input_at, type_ink};
use crate::app::{App, Dest, Edit, FILTERS, Hit, Overlay};
use crate::util::{truncate, truncate_left};

const HELP: [(&str, &str); 22] = [
    ("→ Enter", "entra na próxima coluna"),
    ("← Esc", "volta por onde veio"),
    ("↑ ↓ j k", "move ou rola"),
    ("g G", "início e fim"),
    ("1 a 9", "pula para a seção (Tab: próxima)"),
    ("Espaço", "o que dá para fazer agora"),
    ("Ctrl+P :", "ir para módulo, seção ou tema"),
    ("[ ]", "troca a aba do detalhe"),
    ("z", "amplia a coluna em foco"),
    ("/ t x o", "busca, filtros, limpa, ordena"),
    ("f n", "favorita e anota o módulo"),
    ("p", "setg: vale para todo módulo"),
    ("e", "digita um payload à mão"),
    (
        "Shift+R",
        "roda no console: módulo (Usar) ou script (Scripts)",
    ),
    ("v", "gera o payload no venomscope (Usar, com payload escolhido)"),
    ("y", "copia os comandos"),
    ("s", "nomeia e guarda os comandos num script"),
    ("m a", "marca o alvo, marca todos"),
    ("n d", "cria; em Alvos, d remove"),
    ("w", "troca de workspace"),
    ("T", "troca o tema"),
    ("q Ctrl+C", "sai"),
];

/// Janela centralizada; clicar fora fecha.
fn window(c: &mut Canvas, w: u16, h: u16, title: &str, foot: &str) -> Rect {
    let a = c.area();
    let (w, h) = (w.min(a.width - 4), h.min(a.height - 2));
    c.dim_all();
    c.hits.clear();
    c.hit(a, Hit::Close);
    let r = Rect::new((a.width - w) / 2, (a.height - h) / 2, w, h);
    c.hit(r, Hit::Nothing);
    c.pane(r, title, "", true, foot)
}

pub fn draw(c: &mut Canvas, app: &App) {
    let Some(o) = app.overlay else { return };
    let cur = app.overlay_cursor;
    match o {
        Overlay::Filters => {
            let foot = "←→ muda · x limpa · Esc fecha";
            let i = window(c, 52, FILTERS.len() as u16 + 2, "Filtros", foot);
            for (n, name) in FILTERS.iter().enumerate() {
                let sel = n == app.filter_cursor;
                let l = row(c, i, n, sel, Hit::FilterRow(n));
                c.put(l.x, l.y, name, if sel { Ink::Fg } else { Ink::Dim }, sel);
                let v = app.filter_value(n);
                let k = if v.is_some() { Ink::Hi } else { Ink::Dim };
                let v = v.unwrap_or_else(|| "todos".into());
                c.put(l.x + 16, l.y, &format!("‹ {v} ›"), k, false);
            }
        }
        Overlay::Menu => {
            let m = app.menu();
            let i = window(c, 40, m.len() as u16 + 2, "Ações", "");
            let off = scroll_offset(0, cur, i.height as usize, m.len());
            for (n, a) in m.iter().enumerate().skip(off).take(i.height as usize) {
                let l = row(c, i, n - off, n == cur, Hit::MenuRow(n));
                c.put(l.x, l.y, a.key, Ink::Acc, true);
                c.put(l.x + 9, l.y, a.what, Ink::Fg, false);
            }
        }
        Overlay::ScriptName => {
            let foot = "Enter salva · Esc cancela";
            let extra = app.scripts.len().min(5) as u16;
            let i = window(c, 58, extra + 5, "Salvar comandos num script", foot);
            c.put(i.x, i.y, "nome", Ink::Acc, true);
            input_at(c, i.x + 5, i.y, i.width - 5, &app.input, app.edit_cursor, Ink::Fg);
            c.put(
                i.x,
                i.y + 2,
                &truncate(
                    "termina em .rc; um nome que já existe acrescenta ao arquivo",
                    i.width as usize,
                ),
                Ink::Dim,
                false,
            );
            if !app.scripts.is_empty() {
                c.put(i.x, i.y + 3, "já existem:", Ink::Dim, false);
                for (n, (name, _)) in app.scripts.iter().take(extra as usize).enumerate() {
                    c.put(i.x + 12, i.y + 3 + n as u16, name, Ink::Sec, false);
                }
            }
        }
        Overlay::Help => {
            let i = window(c, 54, HELP.len() as u16 + 2, "Ajuda", "");
            for (n, (k, what)) in HELP.iter().enumerate().take(i.height as usize) {
                c.put(i.x, i.y + n as u16, k, Ink::Acc, true);
                let what = truncate(what, i.width.saturating_sub(11) as usize);
                c.put(i.x + 11, i.y + n as u16, &what, Ink::Fg, false);
            }
        }
        Overlay::Workspaces => {
            let n = app.workspaces.len();
            let typing = app.edit == Some(Edit::NewWorkspace);
            let h = n as u16 + 2 + u16::from(typing);
            let foot = "Enter troca · n cria";
            let mut i = window(c, 46, h, "Workspaces", foot);
            if typing {
                let y = i.bottom() - 1;
                c.put(i.x, y, "nome", Ink::Acc, true);
                input_at(c, i.x + 5, y, i.width - 5, &app.input, app.edit_cursor, Ink::Fg);
                i.height -= 1;
            }
            let off = scroll_offset(0, cur, i.height as usize, n);
            for (n, w) in app
                .workspaces
                .iter()
                .enumerate()
                .skip(off)
                .take(i.height as usize)
            {
                let l = row(c, i, n - off, n == cur && !typing, Hit::WorkspaceRow(n));
                let on = n == app.ws;
                let (s, k) = if on {
                    ("◆", Ink::Acc)
                } else {
                    ("◇", Ink::Dim)
                };
                c.put(l.x, l.y, s, k, false);
                c.put(l.x + 2, l.y, &truncate(w, 28), Ink::Fg, on);
                let q = app.hosts.iter().filter(|h| h.ws == *w).count();
                c.right(
                    l.right(),
                    l.y,
                    &if q == 1 {
                        "1 host".into()
                    } else {
                        format!("{q} hosts")
                    },
                    Ink::Dim,
                    false,
                );
            }
        }
        Overlay::Palette => {
            let i = window(c, 70, 18, "Ir para", "");
            c.put(i.x, i.y, "›", Ink::Acc, true);
            input_at(c, i.x + 2, i.y, i.width - 2, &app.input, app.edit_cursor, Ink::Fg);
            c.put(
                i.x,
                i.y + 1,
                &"─".repeat(i.width as usize),
                Ink::Line,
                false,
            );
            let i = Rect::new(i.x, i.y + 2, i.width, i.height - 2);
            if app.palette.is_empty() {
                c.put(i.x, i.y, "Nada com esse nome.", Ink::Dim, false);
            }
            let off = scroll_offset(0, cur, i.height as usize, app.palette.len());
            for (n, &d) in app
                .palette
                .iter()
                .enumerate()
                .skip(off)
                .take(i.height as usize)
            {
                let l = row(c, i, n - off, n == cur, Hit::PaletteRow(n));
                let (kind, name) = app.dest_label(d);
                let (k, name) = match d {
                    Dest::Module(_) => (type_ink(kind), super::short(name, kind)),
                    _ => (Ink::Dim, name),
                };
                c.put(l.x, l.y, kind, k, false);
                let name = truncate_left(name, l.width.saturating_sub(11) as usize);
                c.put(l.x + 11, l.y, &name, Ink::Fg, n == cur);
            }
        }
    }
}

fn row(c: &mut Canvas, i: Rect, n: usize, sel: bool, hit: Hit) -> Rect {
    let l = Rect::new(i.x, i.y + n as u16, i.width, 1);
    if sel {
        c.selected(l, true);
    }
    c.hit(l, hit);
    l
}
