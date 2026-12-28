//! Tela Sessões: sessões abertas pelo Metasploit. Interface desta fase.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::Paragraph;

use super::{block, inner, para};
use crate::app::App;

pub fn draw(f: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    f.render_widget(block(&t, "Sessões"), area);
    let i = inner(area);
    let tip = "Sessões abertas (shell, meterpreter) aparecem aqui para interagir ou encerrar. Nenhuma sessão aberta.";
    f.render_widget(Paragraph::new(para(tip, t.dim(), i.width as usize)), i);
}
