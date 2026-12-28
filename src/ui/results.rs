//! Tela Resultados: histórico de execuções da sessão. Interface desta fase.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::Paragraph;

use super::{block, inner, para};
use crate::app::App;

pub fn draw(f: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme;
    f.render_widget(block(&t, "Resultados"), area);
    let i = inner(area);
    let tip = "O que você rodar na aba Usar aparece aqui: comando, saída e sessões abertas, com opção de salvar em Markdown. Ainda sem execuções nesta sessão.";
    f.render_widget(Paragraph::new(para(tip, t.dim(), i.width as usize)), i);
}
