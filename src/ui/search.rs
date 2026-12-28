//! Tela de Busca (e Favoritos): lista filtrável à esquerda, detalhe do módulo
//! escolhido à direita com a explicação em pt-BR e a descrição original.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use super::theme::Theme;
use super::{blank, block, heading, inner, kv_lines, line_at, mtype_help, para, scroll_offset};
use crate::app::{App, FILTERS, Hit, Tab};
use crate::msf::catalog::Module;
use crate::msf::rank::{rank_help, rank_name};
use crate::util::truncate;

pub fn split(area: Rect) -> [Rect; 2] {
    let left = (area.width * 2 / 5).clamp(34, 52);
    Layout::horizontal([Constraint::Length(left), Constraint::Min(20)]).areas(area)
}

pub fn draw(f: &mut Frame, app: &mut App, area: Rect) {
    let [l, r] = split(area);
    draw_list(f, app, l);
    draw_detail(f, app, r);
}

fn draw_list(f: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let fav_tab = app.tab == Tab::Favoritos;
    f.render_widget(block(&t, if fav_tab { "Favoritos" } else { "Busca" }), area);
    let i = inner(area);
    let w = i.width as usize;

    // linha de busca
    let search = if app.typing {
        Line::from(vec![
            Span::styled("/ ", t.accent()),
            Span::styled(app.query.clone(), t.value()),
            Span::styled("▏", t.accent()),
        ])
    } else if app.query.is_empty() {
        Line::from(vec![
            Span::styled("/ ", t.accent()),
            Span::styled("buscar (nome, CVE, porta, serviço...)", t.dim()),
        ])
    } else {
        Line::from(vec![
            Span::styled("/ ", t.accent()),
            Span::styled(truncate(&app.query, w.saturating_sub(2)), t.value()),
        ])
    };
    f.render_widget(Paragraph::new(search), line_at(i, 0));
    app.hits.push((line_at(i, 0), Hit::Search));

    // filtros (duas linhas de até 3)
    draw_filters(f, app, i, w);

    // situação
    let vis = app.visible();
    let status = format!("{} de {} módulos", vis.len(), app.modules.len());
    f.render_widget(
        Paragraph::new(Span::styled(truncate(&status, w), t.dim())),
        line_at(i, 3),
    );

    // lista
    let list = Rect {
        y: i.y + 4,
        height: i.height.saturating_sub(4),
        ..i
    };
    if vis.is_empty() {
        let msg = if fav_tab {
            "Nenhum favorito aqui. Em Busca, escolha um módulo e pressione f."
        } else if app.modules.is_empty() {
            "Catálogo vazio. Rode o msfconsole uma vez para gerar o cache."
        } else {
            "Nada encontrado. x limpa a busca e os filtros."
        };
        f.render_widget(Paragraph::new(para(msg, t.dim(), w)), list);
        return;
    }
    let h = list.height as usize;
    let cur = app.sel.min(vis.len() - 1);
    let off = scroll_offset(app.offset, cur, h, vis.len());
    app.offset = off;
    let mut lines = Vec::new();
    for (n, &idx) in vis.iter().enumerate().skip(off).take(h) {
        lines.push(row_line(
            &t,
            &app.modules[idx],
            app.is_fav(&app.modules[idx].fullname),
            n == cur,
            w,
        ));
        app.hits
            .push((line_at(list, (n - off) as u16), Hit::Row(n)));
    }
    f.render_widget(Paragraph::new(lines), list);
}

/// Uma linha da lista: ★ · nome curto · ano · rank · check.
fn row_line(t: &Theme, m: &Module, fav: bool, sel: bool, w: usize) -> Line<'static> {
    let star = if fav { "★ " } else { "  " };
    let year = m.year.map(|y| y.to_string()).unwrap_or_else(|| "—".into());
    let check = if m.check { "✓" } else { "—" };
    let rank = rank_name(m.rank);
    // colunas à direita: ano(4) rank(9) check(1), com espaços
    let right = format!("{year:>4} {rank:<9} {check}");
    let rw = right.width();
    let short = m.fullname.trim_start_matches(&format!("{}/", m.mtype));
    let name = format!("{star}{short}");
    let name = truncate(&name, w.saturating_sub(rw + 1));
    let pad = w.saturating_sub(name.width() + rw);
    let base = if sel { t.selected() } else { t.normal() };
    Line::from(vec![
        Span::styled(format!("{name}{}", " ".repeat(pad)), base),
        Span::styled(format!("{year:>4} "), if sel { base } else { t.dim() }),
        Span::styled(
            format!("{rank:<9} "),
            if sel { base } else { t.rank_style(m.rank) },
        ),
        Span::styled(
            check.to_string(),
            if sel {
                base
            } else if m.check {
                t.ok()
            } else {
                t.dim()
            },
        ),
    ])
}

fn draw_filters(f: &mut Frame, app: &mut App, i: Rect, w: usize) {
    let t = app.theme;
    let seg = (w / 3).max(1);
    for row in 0..2 {
        let mut spans = Vec::new();
        for col in 0..3 {
            let k = row * 3 + col;
            if k >= FILTERS.len() {
                break;
            }
            let v = app.filter_value(k);
            let txt = truncate(
                &format!("{}:{}", FILTERS[k], v.as_deref().unwrap_or("todos")),
                seg.saturating_sub(1),
            );
            let pad = seg.saturating_sub(txt.width());
            let focused = app.filter_cursor == k;
            let st = if focused {
                t.accent().add_modifier(Modifier::UNDERLINED)
            } else if v.is_some() {
                t.accent()
            } else {
                t.dim()
            };
            spans.push(Span::styled(format!("{txt}{}", " ".repeat(pad)), st));
            app.hits.push((
                Rect {
                    x: i.x + (col * seg) as u16,
                    y: i.y + 1 + row as u16,
                    width: seg as u16,
                    height: 1,
                },
                Hit::Filter(k),
            ));
        }
        f.render_widget(
            Paragraph::new(Line::from(spans)),
            line_at(i, 1 + row as u16),
        );
    }
}

fn draw_detail(f: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let Some(m) = app.selected().cloned() else {
        f.render_widget(block(&t, "Módulo"), area);
        let tip = "Escolha um módulo à esquerda. Aqui aparece o que ele faz, o rank, o check e os riscos. Enter abre em Usar.";
        f.render_widget(
            Paragraph::new(para(tip, t.dim(), inner(area).width as usize)),
            inner(area),
        );
        return;
    };
    f.render_widget(block(&t, "Módulo escolhido"), area);
    let i = inner(area);
    let w = i.width as usize;
    let k = |x: &str| vec![Span::styled(x.to_string(), t.dim())];
    let v = |x: String, st: Style| vec![Span::styled(x, st)];

    let mut lines = vec![Line::from(Span::styled(m.fullname.clone(), t.bold()))];
    lines.push(blank());

    // O que é (explicação pt-BR do tipo)
    lines.push(heading(&t, "O que é"));
    lines.push(Line::from(Span::styled(m.name.clone(), t.value())));
    lines.extend(para(mtype_help(&m.mtype), t.normal(), w));
    lines.push(blank());

    // Ficha
    lines.push(heading(&t, "Ficha"));
    let mut rows = vec![
        (k("Tipo"), v(m.mtype.clone(), t.normal())),
        (
            k("Rank"),
            vec![
                Span::styled(rank_name(m.rank).to_string(), t.rank_style(m.rank)),
                Span::styled(format!(" — {}", rank_help(m.rank)), t.dim()),
            ],
        ),
        (
            k("Check"),
            if m.check {
                v(
                    "sim — dá para testar se o alvo é vulnerável antes de rodar".into(),
                    t.ok(),
                )
            } else {
                v(
                    "não — não há teste prévio; só rodando para saber".into(),
                    t.dim(),
                )
            },
        ),
    ];
    if !m.platform.is_empty() {
        rows.push((k("Plataforma"), v(m.platform.clone(), t.normal())));
    }
    rows.push((
        k("Disclosure"),
        v(
            m.year.map(|y| y.to_string()).unwrap_or_else(|| "—".into()),
            t.normal(),
        ),
    ));
    if let Some(p) = m.rport {
        rows.push((k("Porta"), v(p.to_string(), t.normal())));
    }
    let cves = m.cve_list();
    if !cves.is_empty() {
        rows.push((k("CVE"), v(cves.join(", "), t.value())));
    }
    lines.extend(kv_lines(&rows, w, 12));
    lines.push(blank());

    // Descrição original (inglês)
    lines.push(heading(&t, "Description (original)"));
    lines.extend(para(&m.description, t.normal(), w));
    lines.push(blank());
    lines.push(Line::from(Span::styled(
        "Enter abre este módulo em Usar · f favorita",
        t.dim(),
    )));

    app.detail_scroll = app.detail_scroll.min(lines.len().saturating_sub(1));
    f.render_widget(
        Paragraph::new(lines).scroll((app.detail_scroll as u16, 0)),
        i,
    );
}
