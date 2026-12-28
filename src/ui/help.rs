//! Tela Ajuda: o que cada aba faz e as teclas.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::{blank, block, heading, inner};
use crate::app::App;

pub fn draw(f: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    f.render_widget(block(&t, "Ajuda"), area);
    let i = inner(area);
    let kv = |key: &str, desc: &str| {
        Line::from(vec![
            Span::styled(format!("{key:<14}"), t.accent()),
            Span::styled(desc.to_string(), t.normal()),
        ])
    };
    let lines = vec![
        heading(&t, "Abas"),
        kv("1 Busca", "procura e filtra módulos do Metasploit"),
        kv("2 Favoritos", "os módulos que você marcou com f"),
        kv(
            "3 Usar",
            "prepara o módulo escolhido (options, payload, target)",
        ),
        kv("4 Resultados", "saída das execuções da sessão"),
        kv("5 Sessões", "sessões abertas para interagir ou encerrar"),
        kv("6 Shell", "console do Metasploit embutido"),
        kv("7 Ajuda", "esta tela"),
        blank(),
        heading(&t, "Teclas"),
        kv("↑ ↓ / j k", "navega a lista"),
        kv("/", "busca por nome, CVE, porta ou serviço"),
        kv("← →", "escolhe o filtro; espaço muda o valor"),
        kv("f", "favorita ou desfavorita o módulo"),
        kv("Enter", "abre o módulo escolhido na aba Usar"),
        kv("x", "limpa a busca e os filtros"),
        kv("Tab", "próxima aba (Shift+Tab volta)"),
        kv("q / Ctrl+C", "sai"),
        blank(),
        Line::from(Span::styled(
            "Tudo que vem do Metasploit (nomes, descrições, options, ranks) fica em inglês, como no msfconsole.",
            t.dim(),
        )),
    ];
    f.render_widget(Paragraph::new(lines), i);
}
