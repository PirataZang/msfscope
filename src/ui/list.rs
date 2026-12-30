//! Coluna do meio: listas, formulário de Usar e as telas que esperam o motor.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::art;
use super::canvas::{Canvas, scroll_offset, width};
use super::theme::{Ink, rank_ink};
use super::{input_at, short, type_ink};
use crate::app::{App, Edit, FILTERS, Focus, Hit, ORDERS, Sec};
use crate::msf::options::{self, OptRow};
use crate::msf::rank::rank_name;
use crate::util::{truncate, truncate_left, wrap};

/// Texto de estado vazio, com ilustração quando sobra espaço.
fn empty(c: &mut Canvas, r: Rect, a: &art::Art, text: &str) {
    let mut y = r.y + 1;
    if r.height >= 12 && r.width >= 20 {
        c.art(r.x + (r.width - 16) / 2, y, a);
        y += 8;
    }
    for l in wrap(text, r.width as usize) {
        if y < r.bottom() {
            c.put(r.x, y, &l, Ink::Dim, false);
        }
        y += 1;
    }
}

/// Ajusta a rolagem da seção e devolve a primeira linha visível.
fn scroll(c: &mut Canvas, app: &mut App, r: Rect, len: usize) -> usize {
    let s = app.sec_index();
    app.sel[s] = app.sel[s].min(len.saturating_sub(1));
    let h = r.height as usize;
    app.off[s] = scroll_offset(app.off[s], app.sel[s], h, len);
    if len > h && h > 0 {
        let y = app.off[s] * (h - 1) / (len - h);
        c.put(r.right() + 1, r.y + y as u16, "┃", Ink::Acc, false);
    }
    app.off[s]
}

/// Linha da lista: fundo da seleção e região clicável.
fn line(c: &mut Canvas, app: &App, r: Rect, n: usize, off: usize) -> (Rect, bool) {
    let l = Rect::new(r.x, r.y + (n - off) as u16, r.width, 1);
    let sel = n == app.cursor();
    if sel {
        c.selected(l, app.foc == Focus::Main);
    }
    c.hit(l, Hit::Row(n));
    (l, sel)
}

pub fn modules(c: &mut Canvas, app: &mut App, r: Rect) {
    // busca
    let typing = app.edit == Some(Edit::Query);
    let mut set: Vec<String> = (0..FILTERS.len())
        .filter_map(|k| app.filter_value(k).map(|v| format!("{}: {v}", FILTERS[k])))
        .collect();
    if set.is_empty() {
        set.push("t filtros".into());
    }
    set.push(format!("ordem: {}", ORDERS[app.order]));
    let top = Rect::new(r.x, r.y, r.width, 3);
    let i = c.pane(top, "", "", typing, &set.join(" · "));
    c.put(i.x, i.y, "/", Ink::Acc, true);
    let w = i.width - 2;
    if typing {
        input_at(c, i.x + 2, i.y, w, &app.query, Ink::Fg);
    } else if app.query.is_empty() {
        let tip = truncate("buscar (nome, CVE, porta, serviço...)", w as usize);
        c.put(i.x + 2, i.y, &tip, Ink::Dim, false);
    } else {
        c.put(
            i.x + 2,
            i.y,
            &truncate(&app.query, w as usize),
            Ink::Fg,
            false,
        );
    }
    c.hit(
        Rect::new(r.x, r.y, r.width, 2),
        Hit::Key(KeyCode::Char('/')),
    );
    c.hit(
        Rect::new(r.x, r.y + 2, r.width, 1),
        Hit::Key(KeyCode::Char('t')),
    );

    // lista
    let vis = app.visible();
    let fav = app.sec == Sec::Favoritos;
    let total = if fav {
        app.favs.len()
    } else {
        app.modules.len()
    };
    let i = c.pane(
        Rect::new(r.x, r.y + 3, r.width, r.height - 3),
        app.sec.label(),
        &format!("{} de {total}", vis.len()),
        app.foc == Focus::Main && !typing,
        "",
    );
    if vis.is_empty() {
        let msg = if fav && app.favs.is_empty() {
            "Nenhum favorito aqui. Em Busca, escolha um módulo e pressione f."
        } else if app.modules.is_empty() {
            "Catálogo vazio. Rode o msfconsole uma vez para gerar o cache."
        } else {
            "Nada encontrado. x limpa a busca e os filtros."
        };
        empty(c, i, &art::AUXILIARY, msg);
        return;
    }
    let off = scroll(c, app, i, vis.len());
    // colunas que cabem: check, rank, ano e tipo, nessa ordem de prioridade
    let (rank, year, kind) = (i.width >= 36, i.width >= 50, i.width >= 72);
    let right = 2 + 10 * u16::from(rank) + 5 * u16::from(year) + 11 * u16::from(kind);
    for (n, &idx) in vis.iter().enumerate().skip(off).take(i.height as usize) {
        let (l, sel) = line(c, app, i, n, off);
        let m = &app.modules[idx];
        let mark = if app.is_fav(&m.fullname) {
            "★"
        } else if app.note(&m.fullname).is_some() {
            "¶"
        } else {
            " "
        };
        c.put(l.x, l.y, mark, Ink::Warn, false);
        let room = l.width.saturating_sub(right + 3) as usize;
        let name = truncate_left(short(&m.fullname, &m.mtype), room);
        c.put(l.x + 2, l.y, &name, Ink::Fg, sel);
        let mut x = l.right() - 1;
        let (tick, k) = if m.check {
            ("✓", Ink::Ok)
        } else {
            ("—", Ink::Dim)
        };
        c.put(x, l.y, tick, k, false);
        if rank {
            x -= 10;
            c.put(x, l.y, rank_name(m.rank), rank_ink(m.rank), false);
        }
        if year {
            x -= 5;
            let y = m.year.map_or("—".into(), |y| y.to_string());
            c.put(x, l.y, &format!("{y:>4}"), Ink::Dim, false);
        }
        if kind {
            x -= 11;
            c.put(x, l.y, &m.mtype, type_ink(&m.mtype), false);
        }
    }
}

/// Resumo do módulo sob a lista, quando a janela não comporta o detalhe.
pub fn summary(c: &mut Canvas, app: &App, r: Rect) {
    let Some(m) = app.current() else {
        c.pane(r, "Módulo", "", false, "");
        return;
    };
    let cve = m.cve_list().first().map(ToString::to_string);
    let foot: Vec<String> = [
        m.mtype.clone(),
        rank_name(m.rank).into(),
        m.platform.clone(),
        cve.unwrap_or_default(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect();
    let i = c.pane(r, &m.name, "", false, &foot.join(" · "));
    let text = m
        .description
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for (n, l) in wrap(&text, i.width as usize).iter().take(3).enumerate() {
        c.put(i.x, i.y + n as u16, l, Ink::Dim, false);
    }
    c.hit(r, Hit::Detail);
}

pub fn usar(c: &mut Canvas, app: &mut App, r: Rect) {
    let on = app.foc == Focus::Main;
    let Some(m) = app.usar_module().cloned() else {
        let i = c.pane(r, "Usar", "", on, "");
        let msg = "Nenhum módulo escolhido. Enter leva à Busca; lá, abra um módulo e tecle Enter de novo para prepará-lo aqui.";
        empty(c, i, &art::EXPLOIT, msg);
        return;
    };
    let cmd_h = if r.height >= 34 { 9 } else { 6 };
    let form = Rect::new(r.x, r.y, r.width, r.height - cmd_h);
    let name = truncate_left(
        short(&m.fullname, &m.mtype),
        r.width.saturating_sub(15) as usize,
    );
    let miss = options::missing_required(&app.opt_rows);
    let i = c.pane(
        form,
        "Usar",
        &name,
        on,
        "conjunto comum; a lista exata vem com o motor",
    );
    let body = Rect::new(i.x, i.y, i.width, i.height - 1);

    if app.opt_rows.is_empty() {
        let msg =
            "Este tipo de módulo não tem options próprias: ele é aplicado ao gerar um payload.";
        empty(c, body, art::of_type(&m.mtype), msg);
    }
    // linhas do formulário, com um respiro entre os grupos quando cabe
    let loose = body.height as usize > app.opt_rows.len();
    let mut rows: Vec<Option<(usize, usize)>> = Vec::new(); // (linha em opt_rows, campo)
    let mut field = 0;
    for (n, row) in app.opt_rows.iter().enumerate() {
        match row {
            OptRow::Group(_) => {
                if n > 0 && loose {
                    rows.push(None);
                }
                rows.push(Some((n, usize::MAX)));
            }
            OptRow::Field(_) => {
                rows.push(Some((n, field)));
                field += 1;
            }
        }
    }
    let cur = app.sel[Sec::Usar.index()];
    let at = rows
        .iter()
        .position(|r| r.is_some_and(|r| r.1 == cur))
        .unwrap_or(0);
    // o cabeçalho do primeiro grupo aparece junto do primeiro campo
    let want = if cur == 0 { 0 } else { at };
    app.off[Sec::Usar.index()] = scroll_offset(
        app.off[Sec::Usar.index()],
        want,
        body.height as usize,
        rows.len(),
    );
    for (y, row) in rows
        .iter()
        .skip(app.off[Sec::Usar.index()])
        .take(body.height as usize)
        .enumerate()
    {
        let Some((n, idx)) = *row else { continue };
        let y = body.y + y as u16;
        match &app.opt_rows[n] {
            OptRow::Group(g) => c.put(body.x, y, &g.to_uppercase(), Ink::Sec, true),
            OptRow::Field(f) => {
                let l = Rect::new(body.x, y, body.width, 1);
                let sel = idx == cur;
                if sel {
                    c.selected(l, on);
                }
                c.hit(l, Hit::Row(idx));
                let k = if sel { Ink::Fg } else { Ink::Dim };
                c.put(l.x, y, &f.name, k, sel);
                let x = l.x + 11;
                let setg = app.is_setg(f);
                let room = l.width.saturating_sub(if setg { 19 } else { 13 });
                if sel && app.edit == Some(Edit::Field) {
                    input_at(c, x, y, room, &f.value, Ink::Fg);
                } else if f.value.is_empty() {
                    let tip = if f.required {
                        "obrigatório"
                    } else {
                        "opcional"
                    };
                    c.put(x, y, &truncate(tip, room as usize), Ink::Dim, false);
                } else {
                    let v = truncate_left(&f.value, room as usize);
                    c.put(x, y, &v, Ink::Sec, false);
                }
                if setg {
                    c.put(l.right() - 6, y, "setg", Ink::Hi, false);
                }
                let (s, k) = match (f.value.trim().is_empty(), f.required) {
                    (false, _) => ("✓", Ink::Ok),
                    (true, true) => ("!", Ink::Warn),
                    _ => ("·", Ink::Dim),
                };
                c.put(l.right() - 1, y, s, k, true);
            }
        }
    }
    let y = i.bottom() - 1;
    if miss.is_empty() {
        c.pill(i.x, y, "pronto: y copia, s guarda", Ink::Ok);
    } else {
        let s = truncate(
            &format!("falta {}", miss.join(", ")),
            i.width.saturating_sub(2) as usize,
        );
        c.pill(i.x, y, &s, Ink::Warn);
    }

    let r = Rect::new(r.x, form.bottom(), r.width, cmd_h);
    let i = c.pane(r, "Comandos", "y copia", false, "");
    let text = app.commands().join("; ");
    let lines = wrap(&text, i.width as usize);
    let h = i.height as usize;
    for (n, l) in lines.iter().take(h).enumerate() {
        let k = if n == 0 { Ink::Hi } else { Ink::Fg };
        c.put(i.x, i.y + n as u16, l, k, false);
    }
    if lines.len() > h {
        c.right(i.right(), i.bottom() - 1, " …", Ink::Hi, true);
    }
    c.hit(r, Hit::Key(KeyCode::Char('y')));
}

/// Linha de criação no pé da lista. Devolve o que sobra para a lista.
fn creating(c: &mut Canvas, app: &App, i: Rect, e: Edit, label: &str, top: bool) -> Rect {
    if app.edit != Some(e) {
        return i;
    }
    let y = if top { i.y } else { i.bottom() - 1 };
    c.put(i.x, y, label, Ink::Acc, true);
    let w = width(label) + 1;
    input_at(
        c,
        i.x + w,
        y,
        i.width.saturating_sub(w),
        &app.input,
        Ink::Fg,
    );
    // a lista vai abaixo do campo (topo) ou acima dele (rodapé)
    let ny = if top { i.y + 1 } else { i.y };
    Rect::new(i.x, ny, i.width, i.height - 1)
}

pub fn scripts(c: &mut Canvas, app: &mut App, r: Rect) {
    let len = app.scripts.len();
    let on = app.foc == Focus::Main;
    let i = c.pane(r, "Scripts", &len.to_string(), on, "");
    let i = creating(c, app, i, Edit::NewScript, "nome", false);
    if len == 0 {
        let msg = "Nenhum script. Em Usar, s guarda os comandos num .rc; aqui, n cria um vazio.";
        empty(c, i, &art::PAYLOAD, msg);
        return;
    }
    let off = scroll(c, app, i, len);
    for n in off..len.min(off + i.height as usize) {
        let (l, sel) = line(c, app, i, n, off);
        let (name, text) = &app.scripts[n];
        let uses = text.lines().filter(|l| l.starts_with("use ")).count();
        let tag = match uses {
            1 => "1 módulo".to_string(),
            n => format!("{n} módulos"),
        };
        c.put(l.x, l.y, "◆", Ink::Acc, false);
        let room = l.width.saturating_sub(width(&tag) + 3) as usize;
        c.put(l.x + 2, l.y, &truncate(name, room), Ink::Fg, sel);
        c.right(l.right(), l.y, &tag, Ink::Dim, false);
    }
}

pub fn hosts(c: &mut Canvas, app: &mut App, r: Rect) {
    let len = app.ws_hosts().len();
    let info = if app.marks.is_empty() {
        format!("{len} · m marca p/ RHOSTS")
    } else {
        format!("{} de {len} → RHOSTS", app.marks.len())
    };
    let i = c.pane(r, "Alvos", &info, app.foc == Focus::Main, "");
    let i = creating(c, app, i, Edit::NewHost, "alvo", true);
    if len == 0 {
        let msg = "Nenhum alvo neste workspace. n adiciona um: endereço, nome e sistema, separados por espaço. Os marcados viram RHOSTS na tela Usar.";
        empty(c, i, &art::SERVER, msg);
        return;
    }
    let off = scroll(c, app, i, len);
    let hosts: Vec<_> = app.ws_hosts().into_iter().cloned().collect();
    for (n, h) in hosts.iter().enumerate().skip(off).take(i.height as usize) {
        let (l, sel) = line(c, app, i, n, off);
        let (s, k) = if app.marks.contains(&h.addr) {
            ("◆", Ink::Acc)
        } else {
            ("◇", Ink::Dim)
        };
        c.put(l.x, l.y, s, k, false);
        let w = l.width;
        let addr = if w >= 32 {
            16
        } else {
            w.saturating_sub(2) as usize
        };
        c.put(l.x + 2, l.y, &truncate(&h.addr, addr), Ink::Fg, sel);
        if w >= 32 {
            let room = if w >= 46 { 15 } else { w - 19 };
            c.put(
                l.x + 19,
                l.y,
                &truncate(&h.name, room as usize),
                Ink::Sec,
                false,
            );
        }
        if w >= 46 {
            c.put(
                l.x + 35,
                l.y,
                &truncate(&h.os, (w - 35) as usize),
                Ink::Dim,
                false,
            );
        }
    }
}

/// Venom: formulário do msfvenom, com o comando montado embaixo.
pub fn venom(c: &mut Canvas, app: &mut App, r: Rect) {
    let on = app.foc == Focus::Main;
    let cmd_h = if r.height >= 34 { 9 } else { 6 };
    let form = Rect::new(r.x, r.y, r.width, r.height - cmd_h);
    let miss = app.venom.missing();
    let i = c.pane(form, "Venom", "payload com msfvenom", on, "");
    let body = Rect::new(i.x, i.y, i.width, i.height - 1);

    let cur = app.sel[Sec::Venom.index()];
    let len = app.venom.fields.len();
    let s = Sec::Venom.index();
    app.off[s] = scroll_offset(app.off[s], cur, body.height as usize, len);
    let off = app.off[s];
    for (n, f) in app
        .venom
        .fields
        .iter()
        .enumerate()
        .skip(off)
        .take(body.height as usize)
    {
        let y = body.y + (n - off) as u16;
        let l = Rect::new(body.x, y, body.width, 1);
        let sel = n == cur;
        if sel {
            c.selected(l, on);
        }
        c.hit(l, Hit::Row(n));
        let k = if sel { Ink::Fg } else { Ink::Dim };
        c.put(l.x, y, f.name, k, sel);
        let x = l.x + 11;
        let room = l.width.saturating_sub(13);
        if sel && app.edit == Some(Edit::Field) {
            input_at(c, x, y, room, &f.value, Ink::Fg);
        } else if !f.choices.is_empty() {
            let v = truncate(&format!("‹ {} ›", f.value), room as usize);
            c.put(x, y, &v, Ink::Sec, false);
        } else if f.value.is_empty() {
            let tip = if Some(f.name) == miss {
                "obrigatório"
            } else {
                "opcional"
            };
            c.put(x, y, &truncate(tip, room as usize), Ink::Dim, false);
        } else {
            c.put(x, y, &truncate_left(&f.value, room as usize), Ink::Sec, false);
        }
        let (mark, mk) = if Some(f.name) == miss {
            ("!", Ink::Warn)
        } else if f.value.trim().is_empty() {
            ("·", Ink::Dim)
        } else {
            ("✓", Ink::Ok)
        };
        c.put(l.right() - 1, y, mark, mk, true);
    }

    let y = i.bottom() - 1;
    match miss {
        None => {
            c.pill(i.x, y, "pronto: y copia, R gera", Ink::Ok);
        }
        Some(m) => {
            c.pill(i.x, y, &format!("falta {m}"), Ink::Warn);
        }
    }

    let r = Rect::new(r.x, form.bottom(), r.width, cmd_h);
    let i = c.pane(r, "Comando", "y copia · R gera", false, "");
    let text = app.venom.command_line();
    let lines = wrap(&text, i.width as usize);
    let h = i.height as usize;
    for (n, l) in lines.iter().take(h).enumerate() {
        let k = if n == 0 { Ink::Hi } else { Ink::Fg };
        c.put(i.x, i.y + n as u16, l, k, false);
    }
    if lines.len() > h {
        c.right(i.right(), i.bottom() - 1, " …", Ink::Hi, true);
    }
    c.hit(r, Hit::Key(KeyCode::Char('y')));
}

/// Console: diz o que faz e abre o msfconsole com Enter.
pub fn engine(c: &mut Canvas, app: &App, r: Rect) {
    let on = app.foc == Focus::Main;
    let i = c.pane(r, app.sec.label(), "Enter abre", on, "");
    let what = "O console completo do Metasploit, com tudo que o msfconsole faz.";
    let w = i.width.min(60);
    let mut y = i.y + i.height.saturating_sub(16) / 3;
    if app.menu || i.height < 30 {
        c.art(i.x + (i.width - 16) / 2, y, &art::POST);
        y += 8;
    }
    let x = i.x + (i.width - w) / 2;
    let now =
        "Enter abre o msfconsole agora. Na tela Usar, Shift+R abre já com use, set e run prontos.";
    for (text, k) in [(what, Ink::Fg), (now, Ink::Dim)] {
        for l in wrap(text, w as usize) {
            if y < i.bottom() {
                c.put(x, y, &l, k, false);
            }
            y += 1;
        }
        y += 1;
    }
}
