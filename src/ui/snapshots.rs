//! Testes de tela por snapshot (insta). Texto puro: só o que fica desenhado.

#[cfg(test)]
mod tests {
    use crate::app::{App, Tab};
    use crate::ui;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn render(tab: Tab, w: u16, h: u16, prep: impl FnOnce(&mut App)) -> String {
        let mut app = App::new(include_str!("../../fixtures/cache_min.json"), None);
        // sem cor: o snapshot captura só o texto, estável entre terminais.
        app.theme.color = false;
        app.tab = tab;
        prep(&mut app);
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ui::draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn busca_120x40() {
        insta::assert_snapshot!(render(Tab::Busca, 120, 40, |_| {}));
    }

    #[test]
    fn busca_80x24() {
        insta::assert_snapshot!(render(Tab::Busca, 80, 24, |_| {}));
    }

    #[test]
    fn favoritos_vazio_80x24() {
        insta::assert_snapshot!(render(Tab::Favoritos, 80, 24, |_| {}));
    }

    #[test]
    fn usar_80x24() {
        insta::assert_snapshot!(render(Tab::Usar, 80, 24, |a| {
            a.chosen = Some("exploit/windows/smb/ms17_010_eternalblue".into());
        }));
    }

    #[test]
    fn ajuda_80x24() {
        insta::assert_snapshot!(render(Tab::Ajuda, 80, 24, |_| {}));
    }
}
