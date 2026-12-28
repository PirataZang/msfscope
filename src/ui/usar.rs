//! Tela Usar: o módulo escolhido em Busca, com subabas de preparação.
//! Fase atual: interface. Os campos de options são montados dinamicamente a
//! partir do metadado do módulo; nada é enviado ao msfconsole.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::{blank, block, heading, inner, para};
use crate::app::App;
use crate::msf::rank::rank_name;

const SUBTABS: [&str; 5] = ["Options", "Advanced", "Payload", "Target", "Info"];

pub fn draw(f: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let Some(full) = app.chosen.clone() else {
        f.render_widget(block(&t, "Usar"), area);
        let tip = "Nenhum módulo escolhido. Vá para a Busca (1), selecione um módulo e pressione Enter para prepará-lo aqui.";
        f.render_widget(
            Paragraph::new(para(tip, t.dim(), inner(area).width as usize)),
            inner(area),
        );
        return;
    };
    let m = app.modules.iter().find(|x| x.fullname == full).cloned();

    let [head, subs, body] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Min(3),
    ])
    .areas(area);

    // cabeçalho
    let mut htxt = vec![Line::from(Span::styled(full.clone(), t.accent()))];
    if let Some(m) = &m {
        htxt.push(Line::from(vec![
            Span::styled(format!("{}  ", m.mtype), t.dim()),
            Span::styled(rank_name(m.rank).to_string(), t.rank_style(m.rank)),
            Span::styled(
                format!("  check: {}", if m.check { "sim" } else { "não" }),
                t.dim(),
            ),
        ]));
    }
    f.render_widget(Paragraph::new(htxt), head);

    // subabas (visuais por enquanto)
    let subline: Vec<Span> = SUBTABS
        .iter()
        .enumerate()
        .flat_map(|(n, s)| {
            [
                Span::styled(
                    format!(" {s} "),
                    if n == 0 { t.tab_on() } else { t.tab_off() },
                ),
                Span::raw(" "),
            ]
        })
        .collect();
    f.render_widget(Paragraph::new(Line::from(subline)), subs);

    // corpo: placeholder honesto desta fase
    f.render_widget(block(&t, "Options"), body);
    let i = inner(body);
    let w = i.width as usize;
    let mut lines = vec![heading(&t, "Preparar o módulo")];
    lines.extend(para(
        "Aqui vão os campos de cada option (RHOSTS, RPORT, payload, target...), montados a partir do próprio módulo, com o obrigatório em destaque.",
        t.normal(),
        w,
    ));
    lines.push(blank());
    lines.push(heading(&t, "Nesta versão"));
    lines.extend(para(
        "A interface está pronta; ligar os campos e a execução ao Metasploit é o próximo passo. Por ora, nada é enviado ao msfconsole.",
        t.dim(),
        w,
    ));
    f.render_widget(Paragraph::new(lines), i);
}
