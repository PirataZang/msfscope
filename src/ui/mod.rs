//! Desenho da interface (ratatui). Só lê o `App`; o único efeito é registrar
//! as regiões clicáveis em `app.hits`.

pub mod help;
pub mod results;
pub mod search;
pub mod sessions;
pub mod shell;
#[cfg(test)]
mod snapshots;
pub mod theme;
pub mod usar;
pub mod widgets;

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

use crate::app::{App, Hit, Tab};

pub const MIN_W: u16 = 80;
pub const MIN_H: u16 = 24;

pub use widgets::{block, heading, inner, kv_lines, line_at, para, scroll_offset, wrap_spans};

/// Abas numa linha, com janela horizontal para manter a selecionada visível.
fn tab_strip(f: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    let short = area.width < 100;
    let items: Vec<String> = Tab::ALL
        .iter()
        .enumerate()
        .map(|(i, tab)| {
            format!(
                " {} {} ",
                i + 1,
                if short { tab.short() } else { tab.label() }
            )
        })
        .collect();
    let sel = app.tab_index();
    let widths: Vec<usize> = items.iter().map(|s| s.width()).collect();
    let total = area.width as usize;
    let mut start = 0;
    while start < sel && widths[start..=sel].iter().sum::<usize>() > total.saturating_sub(2) {
        start += 1;
    }
    let mut spans = Vec::new();
    let mut x = area.x;
    if start > 0 {
        spans.push(Span::styled("‹", t.tab_off()));
        x += 1;
    }
    for i in start..items.len() {
        let w = widths[i] as u16;
        if x + w > area.x + area.width {
            spans.push(Span::styled("›", t.tab_off()));
            break;
        }
        let st = if i == sel { t.tab_on() } else { t.tab_off() };
        spans.push(Span::styled(items[i].clone(), st));
        app.hits.push((
            Rect {
                x,
                y: area.y,
                width: w,
                height: 1,
            },
            Hit::Tab(i),
        ));
        x += w;
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    app.hits.clear();
    let t = app.theme;

    if area.width < MIN_W || area.height < MIN_H {
        let msg = Paragraph::new(vec![
            Line::styled("Janela pequena demais.", t.err()),
            Line::raw("O msfscope precisa de ao menos 80x24."),
            Line::raw(format!("Agora: {}x{}", area.width, area.height)),
        ])
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
        f.render_widget(msg, area);
        return;
    }

    let [title, tabs, body, foot] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .areas(area);

    // título
    let left = Line::from(vec![
        Span::styled(" msfscope ", t.accent()),
        Span::styled("· Metasploit Framework", t.dim()),
    ]);
    let count = format!("{} módulos ", app.modules.len());
    f.render_widget(Paragraph::new(left), title);
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(count, t.dim()))).alignment(Alignment::Right),
        title,
    );

    tab_strip(f, app, tabs);

    match app.tab {
        Tab::Busca | Tab::Favoritos => search::draw(f, app, body),
        Tab::Usar => usar::draw(f, app, body),
        Tab::Resultados => results::draw(f, app, body),
        Tab::Sessoes => sessions::draw(f, app, body),
        Tab::Shell => shell::draw(f, app, body),
        Tab::Ajuda => help::draw(f, app, body),
    }

    // rodapé: dicas ou mensagem de status
    let hint = footer_hint(app);
    let foot_line = if app.status.is_empty() {
        Line::from(Span::styled(hint, t.dim()))
    } else {
        Line::from(Span::styled(
            crate::util::truncate(&app.status, area.width as usize),
            t.warn(),
        ))
    };
    f.render_widget(Paragraph::new(foot_line), foot);
}

fn footer_hint(app: &App) -> String {
    match app.tab {
        Tab::Busca | Tab::Favoritos => {
            " ↑↓ navegar  Enter usar  f favoritar  / buscar  ←→ filtro  espaço muda  x limpa  Tab abas  q sair".into()
        }
        Tab::Usar => " PgUp/PgDn rolar  Tab abas  q sair".into(),
        _ => " Tab abas  q sair".into(),
    }
}

/// Explicação curta em pt-BR de um tipo de módulo.
pub fn mtype_help(mtype: &str) -> &'static str {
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

/// `Line` em branco, atalho de leitura.
pub fn blank() -> Line<'static> {
    Line::raw("")
}
