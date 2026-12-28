//! Estado da interface e teclado. Não desenha; `ui` só lê daqui.
//! Fase atual: interface sobre o catálogo local. Nada é enviado ao msfconsole.

use std::path::PathBuf;

use ratatui::layout::Rect;

use crate::msf::catalog::{self, Module};
use crate::msf::favorites;
use crate::msf::search::{self, Filters};
use crate::ui::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Busca,
    Favoritos,
    Usar,
    Resultados,
    Sessoes,
    Shell,
    Ajuda,
}

impl Tab {
    pub const ALL: [Tab; 7] = [
        Tab::Busca,
        Tab::Favoritos,
        Tab::Usar,
        Tab::Resultados,
        Tab::Sessoes,
        Tab::Shell,
        Tab::Ajuda,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Tab::Busca => "Busca",
            Tab::Favoritos => "Favoritos",
            Tab::Usar => "Usar",
            Tab::Resultados => "Resultados",
            Tab::Sessoes => "Sessões",
            Tab::Shell => "Shell",
            Tab::Ajuda => "Ajuda",
        }
    }
    /// Nome curto para terminais de 80 colunas.
    pub fn short(self) -> &'static str {
        match self {
            Tab::Favoritos => "Favs",
            Tab::Resultados => "Result.",
            Tab::Sessoes => "Sessões",
            _ => self.label(),
        }
    }
}

/// Região clicável registrada a cada quadro.
#[derive(Clone, Copy, Debug)]
pub enum Hit {
    Tab(usize),
    Row(usize),
    Filter(usize),
    Search,
}

/// Os cinco filtros da tela de Busca, cada um com um ciclo de opções.
pub const FILTERS: [&str; 5] = ["Tipo", "Plataforma", "Rank", "Check", "Ano"];

#[derive(Default)]
pub struct App {
    pub modules: Vec<Module>,
    pub favorites_dir: Option<PathBuf>,
    pub favs: Vec<String>,

    pub tab: Tab,
    pub theme: Theme,

    pub query: String,
    pub typing: bool,
    /// Índice de cada filtro em suas opções (0 = "todos").
    pub filters: [usize; 5],

    pub sel: usize,
    pub offset: usize,
    pub detail_scroll: usize,
    /// Qual dos cinco filtros as setas ←/→ destacam.
    pub filter_cursor: usize,

    /// Módulo escolhido para a aba Usar (fullname).
    pub chosen: Option<String>,

    pub status: String,
    pub hits: Vec<(Rect, Hit)>,
    pub should_quit: bool,
}

impl App {
    pub fn new(cache_json: &str, favorites_dir: Option<PathBuf>) -> App {
        let modules = catalog::load_cache(cache_json);
        let favs = favorites_dir
            .as_deref()
            .map(favorites::load)
            .unwrap_or_default();
        let empty = modules.is_empty();
        App {
            modules,
            favorites_dir,
            favs,
            theme: Theme::from_env(),
            status: if empty {
                "Cache de módulos vazio ou não encontrado em ~/.msf4/store. Rode o msfconsole uma vez para gerá-lo.".into()
            } else {
                String::new()
            },
            ..Default::default()
        }
    }

    // ---- filtros ----

    /// Opções do filtro `k` (a primeira é sempre "todos").
    pub fn filter_options(&self, k: usize) -> Vec<String> {
        match k {
            0 => {
                let mut t: Vec<String> = Vec::new();
                for m in &self.modules {
                    if !m.mtype.is_empty() && !t.contains(&m.mtype) {
                        t.push(m.mtype.clone());
                    }
                }
                t.sort();
                t
            }
            1 => vec!["Windows", "Linux", "Unix", "PHP", "OSX", "Java", "Android"]
                .into_iter()
                .map(String::from)
                .collect(),
            2 => ["excellent", "great", "good", "normal", "average", "low"]
                .into_iter()
                .map(String::from)
                .collect(),
            3 => vec!["com check".to_string()],
            4 => ["2024", "2020", "2015", "2010"]
                .into_iter()
                .map(String::from)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Valor exibido do filtro `k`, ou None quando está em "todos".
    pub fn filter_value(&self, k: usize) -> Option<String> {
        let i = self.filters[k];
        if i == 0 {
            None
        } else {
            self.filter_options(k).get(i - 1).cloned()
        }
    }

    /// Monta os Filters (lógica pura) a partir do estado dos cinco ciclos.
    pub fn active_filters(&self) -> Filters {
        let rank_min = self.filter_value(2).map(|n| match n.as_str() {
            "excellent" => 600,
            "great" => 500,
            "good" => 400,
            "normal" => 300,
            "average" => 200,
            _ => 100,
        });
        Filters {
            mtype: self.filter_value(0),
            platform: self.filter_value(1),
            rank_min,
            check_only: self.filters[3] != 0,
            year_min: self.filter_value(4).and_then(|y| y.parse().ok()),
        }
    }

    pub fn cycle_filter(&mut self, k: usize, d: isize) {
        let n = self.filter_options(k).len() as isize + 1;
        self.filters[k] = (self.filters[k] as isize + d).rem_euclid(n) as usize;
        self.sel = 0;
        self.offset = 0;
    }

    pub fn clear_filters(&mut self) {
        self.filters = [0; 5];
        self.query.clear();
        self.sel = 0;
        self.offset = 0;
    }

    // ---- lista visível ----

    /// Índices (em `modules`) que a aba atual mostra, já filtrados e ordenados.
    pub fn visible(&self) -> Vec<usize> {
        let base = search::search(&self.modules, &self.query, &self.active_filters());
        if self.tab == Tab::Favoritos {
            base.into_iter()
                .filter(|&i| self.favs.contains(&self.modules[i].fullname))
                .collect()
        } else {
            base
        }
    }

    pub fn selected(&self) -> Option<&Module> {
        let v = self.visible();
        v.get(self.sel.min(v.len().saturating_sub(1)))
            .map(|&i| &self.modules[i])
    }

    pub fn is_fav(&self, fullname: &str) -> bool {
        self.favs.iter().any(|f| f == fullname)
    }

    pub fn toggle_fav(&mut self) {
        let Some(name) = self.selected().map(|m| m.fullname.clone()) else {
            return;
        };
        match self.favorites_dir.as_deref() {
            Some(dir) => match favorites::toggle(dir, &name) {
                Ok(_) => self.favs = favorites::load(dir),
                Err(e) => self.status = format!("Não deu para salvar o favorito: {e}"),
            },
            None => self.status = "Sem pasta Documentos para salvar favoritos.".into(),
        }
    }

    // ---- navegação ----

    fn move_sel(&mut self, d: isize) {
        let len = self.visible().len();
        if len == 0 {
            return;
        }
        self.sel = (self.sel as isize + d).rem_euclid(len as isize) as usize;
    }

    pub fn tab_index(&self) -> usize {
        Tab::ALL.iter().position(|&t| t == self.tab).unwrap_or(0)
    }

    pub fn go_tab(&mut self, i: usize) {
        if let Some(&t) = Tab::ALL.get(i) {
            self.tab = t;
            self.detail_scroll = 0;
        }
    }

    pub fn on_hit(&mut self, hit: Hit) {
        match hit {
            Hit::Tab(i) => self.go_tab(i),
            Hit::Row(n) => {
                self.sel = n;
                self.detail_scroll = 0;
            }
            Hit::Filter(k) => self.cycle_filter(k, 1),
            Hit::Search => self.typing = true,
        }
    }

    pub fn on_key(&mut self, key: ratatui::crossterm::event::KeyEvent) {
        use ratatui::crossterm::event::{KeyCode, KeyModifiers};
        let listing = matches!(self.tab, Tab::Busca | Tab::Favoritos);

        if self.typing {
            match key.code {
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.query.clear();
                    self.sel = 0;
                }
                KeyCode::Char(c) => {
                    self.query.push(c);
                    self.sel = 0;
                }
                KeyCode::Backspace => {
                    self.query.pop();
                    self.sel = 0;
                }
                KeyCode::Enter | KeyCode::Esc => self.typing = false,
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true;
            }
            KeyCode::Char(d @ '1'..='7') => self.go_tab(d as usize - '1' as usize),
            KeyCode::Tab => self.go_tab((self.tab_index() + 1) % Tab::ALL.len()),
            KeyCode::BackTab => {
                self.go_tab((self.tab_index() + Tab::ALL.len() - 1) % Tab::ALL.len())
            }
            KeyCode::Char('/') if listing => self.typing = true,
            KeyCode::Char('x') if listing => self.clear_filters(),
            KeyCode::Char('f') if listing => self.toggle_fav(),
            KeyCode::Up | KeyCode::Char('k') if listing => self.move_sel(-1),
            KeyCode::Down | KeyCode::Char('j') if listing => self.move_sel(1),
            KeyCode::Left if listing => {
                self.filter_cursor = (self.filter_cursor + FILTERS.len() - 1) % FILTERS.len();
            }
            KeyCode::Right if listing => {
                self.filter_cursor = (self.filter_cursor + 1) % FILTERS.len();
            }
            KeyCode::Char(' ') if listing => self.cycle_filter(self.filter_cursor, 1),
            KeyCode::Enter if listing => {
                if let Some(m) = self.selected() {
                    self.chosen = Some(m.fullname.clone());
                    self.tab = Tab::Usar;
                    self.detail_scroll = 0;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        App::new(include_str!("../fixtures/cache_min.json"), None)
    }

    #[test]
    fn loads_and_lists() {
        let a = app();
        assert_eq!(a.modules.len(), 4);
        assert_eq!(a.visible().len(), 4);
    }

    #[test]
    fn number_keys_switch_tabs() {
        let mut a = app();
        a.go_tab(2);
        assert_eq!(a.tab, Tab::Usar);
    }

    #[test]
    fn typing_filters() {
        let mut a = app();
        a.typing = true;
        for c in "eternal".chars() {
            a.query.push(c);
        }
        assert_eq!(a.visible().len(), 1);
    }

    #[test]
    fn favorites_tab_shows_only_favs() {
        let mut a = app();
        a.tab = Tab::Favoritos;
        assert_eq!(a.visible().len(), 0);
        a.favs.push("exploit/unix/ftp/vsftpd_234_backdoor".into());
        assert_eq!(a.visible().len(), 1);
    }

    #[test]
    fn enter_chooses_module_for_usar() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};
        let mut a = app();
        a.on_key(KeyEvent::from(KeyCode::Enter));
        assert_eq!(a.tab, Tab::Usar);
        assert!(a.chosen.is_some());
    }
}
