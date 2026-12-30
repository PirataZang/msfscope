//! Testes de tela por snapshot (insta). Texto puro: só o que fica desenhado.

#[cfg(test)]
mod tests {
    use crate::app::{App, Focus, Overlay};
    use crate::ui;
    use crate::ui::theme::Depth;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent};

    const EB: &str = "exploit/windows/smb/ms17_010_eternalblue";

    fn app() -> App {
        let mut app = App::new(include_str!("../../fixtures/cache_min.json"), None);
        app.theme.depth = Depth::Mono;
        app
    }

    fn keys(a: &mut App, s: &str) {
        for c in s.chars() {
            a.on_key(KeyEvent::from(match c {
                '\n' => KeyCode::Enter,
                c => KeyCode::Char(c),
            }));
        }
    }

    fn draw(app: &mut App, w: u16, h: u16) -> String {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| ui::draw(f, app)).unwrap();
        let buf = term.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buf.area.height {
            let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            out.push_str(line.trim_end());
            out.push('\n');
        }
        out
    }

    fn render(w: u16, h: u16, prep: impl FnOnce(&mut App)) -> String {
        let mut a = app();
        prep(&mut a);
        draw(&mut a, w, h)
    }

    #[test]
    fn inicio_120x40() {
        insta::assert_snapshot!(render(120, 40, |a| {
            a.use_module(EB);
            keys(a, "4n10.0.0.5 srv Windows 10\nn10.0.0.6 web Linux\nm1");
            a.say("");
        }));
    }

    #[test]
    fn inicio_vazio_80x24() {
        insta::assert_snapshot!(render(80, 24, |_| {}));
    }

    #[test]
    fn busca_120x40() {
        insta::assert_snapshot!(render(120, 40, |a| keys(a, "2")));
    }

    #[test]
    fn busca_80x24() {
        insta::assert_snapshot!(render(80, 24, |a| keys(a, "2")));
    }

    #[test]
    fn detalhe_80x24() {
        insta::assert_snapshot!(render(80, 24, |a| keys(a, "2\n")));
    }

    #[test]
    fn favoritos_vazio_80x24() {
        insta::assert_snapshot!(render(80, 24, |a| keys(a, "3")));
    }

    #[test]
    fn usar_120x40() {
        insta::assert_snapshot!(render(120, 40, |a| a.use_module(EB)));
    }

    #[test]
    fn usar_80x24() {
        insta::assert_snapshot!(render(80, 24, |a| a.use_module(EB)));
    }

    #[test]
    fn scripts_80x24() {
        insta::assert_snapshot!(render(80, 24, |a| {
            a.use_module(EB);
            keys(a, "s\n6"); // salva pelo modal e vai para a seção Scripts (agora 6)
        }));
    }

    #[test]
    fn salvar_script_80x24() {
        insta::assert_snapshot!(render(80, 24, |a| {
            a.use_module(EB);
            keys(a, "s");
        }));
    }

    #[test]
    fn hosts_120x40() {
        insta::assert_snapshot!(render(120, 40, |a| {
            keys(a, "4n10.0.0.5 srv Windows 10\nm");
        }));
    }

    #[test]
    fn console_80x24() {
        insta::assert_snapshot!(render(80, 24, |a| keys(a, "8")));
    }

    #[test]
    fn venom_120x40() {
        // Vai para Venom (seção 7), desce até LHOST e preenche.
        insta::assert_snapshot!(render(120, 40, |a| keys(a, "7j\n10.0.0.1\n")));
    }

    #[test]
    fn filtros_80x24() {
        insta::assert_snapshot!(render(80, 24, |a| {
            a.filters[2] = 1;
            keys(a, "2tjj");
        }));
    }

    #[test]
    fn ajuda_80x24() {
        insta::assert_snapshot!(render(80, 24, |a| a.open(Overlay::Help)));
    }

    /// Nenhuma tela pode estourar, em nenhum foco, aba ou janela.
    fn sweep(depth: Depth, w: u16, h: u16) {
        for s in 0..9 {
            for foc in [Focus::Rail, Focus::Main, Focus::Detail] {
                let mut a = app();
                a.theme.depth = depth;
                a.use_module(EB);
                keys(&mut a, "s");
                a.go_section(s);
                a.foc = foc;
                for t in 0..5 {
                    a.info_tab = t;
                    a.usar_tab = t.min(3);
                    a.zoom = !a.zoom;
                    draw(&mut a, w, h);
                }
                for o in [
                    Overlay::Filters,
                    Overlay::Menu,
                    Overlay::Help,
                    Overlay::Workspaces,
                    Overlay::Palette,
                ] {
                    a.edit = None;
                    a.open(o);
                    draw(&mut a, w, h);
                }
            }
        }
    }

    // um teste por caso, para o cargo rodar em paralelo
    macro_rules! sweeps {
        ($($name:ident: $d:ident $w:literal $h:literal;)*) => {
            $(#[test] fn $name() { sweep(Depth::$d, $w, $h); })*
        };
    }
    sweeps! {
        sweep_true_1x1: True 1 1;
        sweep_true_79x24: True 79 24;
        sweep_true_80x24: True 80 24;
        sweep_true_99x31: True 99 31;
        sweep_true_100x33: True 100 33;
        sweep_true_240x70: True 240 70;
        sweep_indexed_1x1: Indexed 1 1;
        sweep_indexed_79x24: Indexed 79 24;
        sweep_indexed_80x24: Indexed 80 24;
        sweep_indexed_99x31: Indexed 99 31;
        sweep_indexed_100x33: Indexed 100 33;
        sweep_indexed_240x70: Indexed 240 70;
        sweep_mono_1x1: Mono 1 1;
        sweep_mono_79x24: Mono 79 24;
        sweep_mono_80x24: Mono 80 24;
        sweep_mono_99x31: Mono 99 31;
        sweep_mono_100x33: Mono 100 33;
        sweep_mono_240x70: Mono 240 70;
    }

    /// Clicar em qualquer ponto da tela também não.
    #[test]
    fn every_hit_is_safe() {
        for s in 0..9 {
            let mut a = app();
            a.use_module(EB);
            a.go_section(s);
            draw(&mut a, 120, 40);
            for (_, h) in a.hits.clone() {
                let mut b = app();
                b.use_module(EB);
                b.go_section(s);
                b.on_hit(h);
                draw(&mut b, 120, 40);
            }
        }
    }
}
