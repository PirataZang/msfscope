//! Tela Shell: console do Metasploit embutido. Interface desta fase.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::{blank, block, heading, inner, para};
use crate::app::App;

pub fn draw(f: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    f.render_widget(block(&t, "Shell"), area);
    let i = inner(area);
    let w = i.width as usize;
    let mut lines = vec![Line::from(Span::styled("msf > ", t.program()))];
    lines.push(blank());
    lines.push(heading(&t, "Console do Metasploit"));
    lines.extend(para(
        "Um console msfconsole embutido para ajustar o que a interface não cobre, com Tab para completar comandos.",
        t.normal(),
        w,
    ));
    lines.push(blank());
    lines.extend(para(
        "A interface está pronta; conectar o console ao Metasploit é o próximo passo.",
        t.dim(),
        w,
    ));
    f.render_widget(Paragraph::new(lines), i);
}
