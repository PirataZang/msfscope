//! Desenho das telas. Só lê `App` (e ajusta rolagens); cada parte registra as
//! regiões clicáveis no `Canvas`.

mod art;
pub mod canvas;
mod detail;
mod home;
mod list;
mod overlay;
mod snapshots;
pub mod theme;

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use crate::app::{App, Edit, Focus, Hit, Sec};
use crate::util::{truncate, truncate_left};
use canvas::{Canvas, width};
use theme::{Ink, type_ink};

pub const MIN_W: u16 = 80;
pub const MIN_H: u16 = 24;

pub fn draw(f: &mut Frame, app: &mut App) {
    let mut c = Canvas {
        buf: f.buffer_mut(),
        t: app.theme,
        hits: Vec::new(),
    };
    let a = c.area();
    c.fill(a, Ink::Bg);
    if a.width < MIN_W || a.height < MIN_H {
        let msg = [
            "Janela pequena demais.".to_string(),
            format!("O msfscope precisa de ao menos {MIN_W}x{MIN_H}."),
            format!("Agora: {}x{}", a.width, a.height),
        ];
        for (y, l) in msg.iter().enumerate() {
            let k = if y == 0 { Ink::Warn } else { Ink::Fg };
            c.put(1, y as u16, l, k, y == 0);
        }
    } else {
        header(&mut c, app);
        body(&mut c, app, Rect::new(0, 1, a.width, a.height - 2));
        footer(&mut c, app);
        overlay::draw(&mut c, app);
    }
    c.finish();
    app.hits = c.hits;
}

fn body(c: &mut Canvas, app: &mut App, r: Rect) {
    let has_detail = app.sec.has_detail();
    if app.zoom && has_detail && app.foc != Focus::Rail {
        match app.foc {
            Focus::Detail => detail::draw(c, app, r),
            _ => main_column(c, app, r),
        }
        return;
    }
    let cols = |ws: [u16; 2]| {
        [
            Rect::new(r.x, r.y, ws[0], r.height),
            Rect::new(r.x + ws[0], r.y, ws[1], r.height),
            Rect::new(r.x + ws[0] + ws[1], r.y, r.width - ws[0] - ws[1], r.height),
        ]
    };
    if r.width < 100 {
        // estreito: trilho e lista, ou lista e detalhe
        if app.foc == Focus::Detail {
            let [m, _, d] = cols([28, 0]);
            main_column(c, app, m);
            detail::draw(c, app, d);
        } else {
            let [l, m, _] = cols([20, r.width - 20]);
            rail(c, app, l);
            if app.sec.is_list() {
                let list = Rect::new(m.x, m.y, m.width, m.height - 5);
                main_column(c, app, list);
                list::summary(c, app, Rect::new(m.x, m.bottom() - 5, m.width, 5));
            } else {
                main_column(c, app, m);
            }
        }
        return;
    }
    let rest = r.width - 22;
    if !has_detail {
        let [l, m, _] = cols([22, rest]);
        rail(c, app, l);
        main_column(c, app, m);
        return;
    }
    let share = if app.foc == Focus::Detail { 42 } else { 56 };
    let [l, m, d] = cols([22, rest * share / 100]);
    rail(c, app, l);
    main_column(c, app, m);
    detail::draw(c, app, d);
}

fn main_column(c: &mut Canvas, app: &mut App, r: Rect) {
    match app.sec {
        Sec::Inicio => home::draw(c, app, r),
        Sec::Busca | Sec::Favoritos => list::modules(c, app, r),
        Sec::Usar => list::usar(c, app, r),
        Sec::Scripts => list::scripts(c, app, r),
        Sec::Hosts => list::hosts(c, app, r),
        Sec::Jobs | Sec::Sessoes | Sec::Console => list::engine(c, app, r),
    }
}

fn header(c: &mut Canvas, app: &App) {
    let w = c.area().width;
    c.fill(Rect::new(0, 0, w, 1), Ink::Pan);
    let ws = truncate(app.workspace(), 24);
    let x = c.pill(0, 0, &format!("◆ {ws}"), Ink::Acc);
    c.hit(Rect::new(0, 0, x, 1), Hit::Key(KeyCode::Char('w')));
    let right = match app.marks.len() {
        0 => format!("{} módulos ", app.modules.len()),
        1 => "◆ 1 alvo em RHOSTS ".into(),
        n => format!("◆ {n} alvos em RHOSTS "),
    };
    let k = if app.marks.is_empty() {
        Ink::Dim
    } else {
        Ink::Hi
    };
    c.right(w, 0, &right, k, false);
    let sec = app.sec.label();
    c.put(x, 0, sec, Ink::Fg, true);
    let named = app.sec == Sec::Usar || (app.sec.is_list() && app.foc == Focus::Detail);
    if named && let Some(m) = app.current() {
        let x = x + width(sec);
        let room = (w - x).saturating_sub(width(&right) + 4);
        let name = truncate_left(short(&m.fullname, &m.mtype), room as usize);
        c.put(x, 0, &format!(" › {name}"), Ink::Fg, true);
    }
}

/// Nome sem o tipo na frente, como nas listas.
fn short<'a>(fullname: &'a str, mtype: &str) -> &'a str {
    fullname
        .strip_prefix(mtype)
        .and_then(|s| s.strip_prefix('/'))
        .unwrap_or(fullname)
}

fn rail(c: &mut Canvas, app: &App, r: Rect) {
    let on = app.foc == Focus::Rail;
    let i = c.pane(r, "msfscope", "", on, "");
    let mut y = i.y;
    let mut group = "";
    for (n, s) in Sec::ALL.into_iter().enumerate() {
        if s.group() != group {
            if !group.is_empty() {
                y += 1;
            }
            group = s.group();
            c.put(i.x, y, group, Ink::Sec, true);
            y += 1;
        }
        let line = Rect::new(i.x, y, i.width, 1);
        let cur = s == app.sec;
        if cur {
            c.selected(line, true);
        }
        let k = if cur { Ink::Fg } else { Ink::Dim };
        let num = if cur { Ink::Acc } else { Ink::Dim };
        c.put(i.x + 1, y, &(n + 1).to_string(), num, cur);
        c.put(i.x + 3, y, s.label(), k, cur);
        let count = match s {
            Sec::Busca => app.modules.len(),
            Sec::Favoritos => app.favs.len(),
            Sec::Scripts => app.scripts.len(),
            Sec::Hosts => app.ws_hosts().len(),
            _ => 0,
        };
        if count > 0 {
            c.right(i.right(), y, &count.to_string(), Ink::Dim, false);
        }
        c.hit(line, Hit::Section(n));
        y += 1;
    }
    // sobra altura: o ícone do que a coluna do lado ainda não ilustra
    if i.bottom() >= y + 8 && i.width >= 16 && !app.sec.is_list() && app.sec != Sec::Usar {
        let a = match app.sec {
            Sec::Hosts => app.current_host().map_or(&art::SELF_PC, home::host_art),
            _ => &art::POST,
        };
        c.art(i.x + (i.width - 16) / 2, i.bottom() - 6, a);
    }
}

fn footer(c: &mut Canvas, app: &App) {
    let a = c.area();
    let y = a.height - 1;
    c.fill(Rect::new(0, y, a.width, 1), Ink::Pan);
    let (mode, k) = match (app.edit, app.foc) {
        (Some(_), _) => ("ESCREVER", Ink::Hi),
        (_, Focus::Rail) => ("TRILHO", Ink::Acc),
        (_, Focus::Main) => ("LISTA", Ink::Acc),
        (_, Focus::Detail) => ("DETALHE", Ink::Sec),
    };
    let mut x = c.pill(0, y, mode, k);
    if let Some(e) = app.edit {
        let hint: &[(&str, &str)] = match e {
            Edit::Query => &[
                ("digite", "filtra na hora"),
                ("Enter", "aplica"),
                ("Ctrl+U", "apaga"),
            ],
            Edit::NewHost => &[("formato", "endereço nome sistema"), ("Enter", "salva")],
            Edit::Palette => &[("↑↓", "escolhe"), ("Enter", "vai"), ("Esc", "fecha")],
            Edit::Field => &[("Enter", "próximo campo"), ("Ctrl+U", "apaga")],
            _ => &[("Enter", "salva"), ("Esc", "desiste"), ("Ctrl+U", "apaga")],
        };
        for (key, what) in hint {
            x = hint_at(c, x, y, key, what);
        }
        return;
    }
    if let Some(s) = app.status() {
        let s = truncate(s, a.width.saturating_sub(x) as usize);
        c.put(x, y, &s, Ink::Hi, true);
        return;
    }
    // Espaço e ? ficam sempre à vista, à direita
    let fixed = |k: &KeyCode| matches!(k, KeyCode::Char(' ' | '?'));
    let (pinned, rest): (Vec<_>, Vec<_>) = app.actions().into_iter().partition(|a| fixed(&a.code));
    let mut end = a.width;
    for p in &pinned {
        let w = width(p.key) + width(p.what) + 2;
        end -= w;
        hint_at(c, end, y, p.key, p.what);
        c.hit(Rect::new(end, y, w - 1, 1), Hit::Key(p.code));
        end -= 1;
    }
    for p in &rest {
        let w = width(p.key) + width(p.what) + 1;
        if x + w > end {
            break;
        }
        c.hit(Rect::new(x, y, w, 1), Hit::Key(p.code));
        x = hint_at(c, x, y, p.key, p.what);
    }
}

fn hint_at(c: &mut Canvas, x: u16, y: u16, key: &str, what: &str) -> u16 {
    c.put(x, y, key, Ink::Acc, true);
    let x = x + width(key) + 1;
    c.put(x, y, what, Ink::Dim, false);
    x + width(what) + 2
}

/// Campo de texto com cursor; mostra o fim quando o valor não cabe.
fn input_at(c: &mut Canvas, x: u16, y: u16, w: u16, text: &str, ink: Ink) {
    let s = truncate_left(text, w.saturating_sub(1) as usize);
    c.put(x, y, &s, ink, false);
    c.put(x + width(&s), y, "▏", Ink::Acc, true);
}

/// Explicação curta em pt-BR de um tipo de módulo.
fn mtype_help(mtype: &str) -> &'static str {
    match mtype {
        "exploit" => "Explora uma falha para obter acesso ou execução.",
        "auxiliary" => "Varre, coleta ou testa sem necessariamente explorar.",
        "payload" => "Código que roda no alvo depois do exploit.",
        "post" => "Roda numa sessão já aberta (coleta, pivô, persistência).",
        "encoder" => "Reescreve um payload para evitar bytes ou assinaturas.",
        "nop" => "Preenche espaço sem fazer nada (sled).",
        "evasion" => "Tenta escapar de antivírus ou defesas.",
        _ => "Módulo do Metasploit.",
    }
}
