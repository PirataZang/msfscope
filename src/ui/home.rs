//! Tela inicial: logo, mapa do workspace, recentes e um retrato do catálogo.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::art::{self, Art};
use super::canvas::{Canvas, width};
use super::theme::{Ink, rank_ink};
use super::{short, type_ink};
use crate::app::{App, Focus, Hit, Host, Sec};
use crate::msf::rank::rank_name;
use crate::util::{truncate, truncate_left};

pub fn host_art(h: &Host) -> &'static Art {
    if h.os.to_lowercase().starts_with("win") {
        &art::WINDOWS
    } else {
        &art::SERVER
    }
}

pub fn draw(c: &mut Canvas, app: &mut App, r: Rect) {
    let tall = r.height >= 30;
    let bh = if tall { 15 } else { 5 };
    let n = app.ws_hosts().len();
    let foot = match n {
        0 => "4 Alvos, n adiciona o primeiro".to_string(),
        1 => "1 alvo".into(),
        n => format!("{n} alvos"),
    };
    let i = c.pane(
        Rect::new(r.x, r.y, r.width, bh),
        "",
        app.workspace(),
        false,
        &foot,
    );
    c.logo(i.x + i.width.saturating_sub(40) / 2, i.y + u16::from(tall));
    if tall {
        map(c, app, Rect::new(i.x, i.y + 5, i.width, 8));
    }

    let left = r.width * 54 / 100;
    let (y, h) = (r.y + bh, r.height - bh);
    recents(c, app, Rect::new(r.x, y, left, h));
    catalog(c, app, Rect::new(r.x + left, y, r.width - left, h));
}

/// Esta máquina ligada aos hosts do workspace; os marcados ficam acesos.
fn map(c: &mut Canvas, app: &App, r: Rect) {
    let hosts = app.ws_hosts();
    let fit = (r.width + 4) / 20;
    let n = fit.min(hosts.len() as u16 + 1);
    let x0 = r.x + (r.width - (n * 20 - 4)) / 2;
    let line = r.y + 6;
    let lhost = app
        .setg
        .iter()
        .find(|g| g.0 == "LHOST")
        .map_or("esta máquina", |g| g.1.as_str());
    for i in 0..n {
        let host = i.checked_sub(1).map(|h| hosts[h as usize]);
        let on = host.is_none_or(|h| app.marks.contains(&h.addr));
        let x = x0 + i * 20;
        let k = match host {
            None => Ink::Acc,
            Some(_) if on => Ink::Ok,
            Some(_) => Ink::Dim,
        };
        c.art(x, r.y, host.map_or(&art::SELF_PC, host_art));
        if i > 0 {
            let wire = if on { Ink::Ok } else { Ink::Line };
            c.put(x - 11, line, &"─".repeat(19), wire, false);
        }
        c.put(x + 8, line, "●", k, false);
        let label = truncate(host.map_or(lhost, |h| &h.addr), 18);
        let pad = 18u16.saturating_sub(width(&label)) / 2;
        c.put((x + pad).saturating_sub(1), line + 1, &label, k, on);
        if host.is_some() {
            c.hit(Rect::new(x, r.y, 16, 8), Hit::Section(Sec::Hosts.index()));
        }
    }
    if hosts.len() as u16 + 1 > n {
        let more = format!("+{}", hosts.len() as u16 + 1 - n);
        c.right(r.right(), line, &more, Ink::Hi, true);
    }
}

fn recents(c: &mut Canvas, app: &App, r: Rect) {
    let on = app.foc == Focus::Main;
    let i = c.pane(r, "Recentes", "", on, "");
    let list = app.recent_modules();
    if list.is_empty() {
        c.put(i.x, i.y, "O que você abrir em Usar", Ink::Dim, false);
        c.put(i.x, i.y + 1, "aparece aqui.", Ink::Dim, false);
    }
    for (n, &idx) in list.iter().enumerate() {
        let m = &app.modules[idx];
        let line = Rect::new(i.x, i.y + n as u16, i.width, 1);
        let sel = n == app.cursor();
        if sel {
            c.selected(line, on);
        }
        c.put(i.x, line.y, "▌", type_ink(&m.mtype), false);
        let room = i.width.saturating_sub(12) as usize;
        let name = truncate_left(short(&m.fullname, &m.mtype), room);
        c.put(i.x + 2, line.y, &name, Ink::Fg, sel);
        let rank = rank_name(m.rank);
        c.put(i.right() - 9, line.y, rank, rank_ink(m.rank), false);
        c.hit(line, Hit::Row(n));
    }
    let y = i.y + 6;
    if i.height < 11 {
        return;
    }
    c.put(i.x, y, "Atalhos", Ink::Sec, true);
    for (n, (key, code, what)) in [
        ("/", '/', "buscar módulo"),
        ("w", 'w', "trocar de workspace"),
        ("Ctrl+P", ':', "ir para qualquer coisa"),
        ("?", '?', "todas as teclas"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = y + 1 + n as u16;
        c.put(i.x, y, key, Ink::Acc, true);
        let room = i.width.saturating_sub(8) as usize;
        c.put(i.x + 8, y, &truncate(what, room), Ink::Dim, false);
        c.hit(Rect::new(i.x, y, i.width, 1), Hit::Key(KeyCode::Char(code)));
    }
}

/// Quantos módulos há de cada tipo, em barras.
fn catalog(c: &mut Canvas, app: &App, r: Rect) {
    let total = app.modules.len();
    let i = c.pane(r, "Catálogo", &total.to_string(), false, "");
    if total == 0 {
        let msg = "Catálogo vazio. Rode o msfconsole uma vez para gerar o cache.";
        for (n, l) in crate::util::wrap(msg, i.width as usize).iter().enumerate() {
            c.put(i.x, i.y + n as u16, l, Ink::Warn, false);
        }
        return;
    }
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for m in &app.modules {
        match counts.iter_mut().find(|x| x.0 == m.mtype) {
            Some(x) => x.1 += 1,
            None => counts.push((&m.mtype, 1)),
        }
    }
    counts.sort_by_key(|x| std::cmp::Reverse(x.1));
    let max = counts[0].1 as f32;
    let step = if i.height >= counts.len() as u16 * 2 {
        2
    } else {
        1
    };
    for (n, (t, q)) in counts.iter().enumerate() {
        let y = i.y + n as u16 * step;
        if y >= i.bottom() {
            break;
        }
        c.put(i.x, y, t, type_ink(t), false);
        c.bar(i.x + 10, y, i.width.saturating_sub(16), *q as f32 / max);
        c.right(i.right(), y, &q.to_string(), Ink::Fg, false);
    }
}
