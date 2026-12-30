//! Estado da interface e teclado. Não desenha; `ui` só lê daqui.
//! Interface sobre o catálogo local. A execução e as sessões/jobs vivos passam por
//! um msfrpcd (ver `msf::rpc`); o loop principal abre um console desse daemon.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use crate::msf::catalog::{self, Module};
use crate::msf::favorites;
use crate::msf::options::{self, OptField, OptRow};
use crate::msf::rpc;
use crate::msf::search::{self, Filters};
use crate::store::{self, Store};
use crate::ui::theme::{THEMES, Theme};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sec {
    #[default]
    Inicio,
    Busca,
    Favoritos,
    Usar,
    Scripts,
    Jobs,
    Hosts,
    Sessoes,
    Console,
}

impl Sec {
    pub const ALL: [Sec; 9] = [
        Sec::Inicio,
        Sec::Busca,
        Sec::Favoritos,
        Sec::Hosts,
        Sec::Usar,
        Sec::Scripts,
        Sec::Jobs,
        Sec::Sessoes,
        Sec::Console,
    ];

    /// Posição da seção no trilho (e número da tecla). Evita índices fixos em `sel`/`off`.
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }
    pub fn label(self) -> &'static str {
        match self {
            Sec::Inicio => "Início",
            Sec::Busca => "Busca",
            Sec::Favoritos => "Favoritos",
            Sec::Usar => "Usar",
            Sec::Scripts => "Scripts",
            Sec::Jobs => "Jobs",
            Sec::Hosts => "Alvos",
            Sec::Sessoes => "Sessões",
            Sec::Console => "Console",
        }
    }
    pub fn group(self) -> &'static str {
        match self {
            Sec::Inicio => "GERAL",
            Sec::Busca | Sec::Favoritos => "MÓDULOS",
            Sec::Hosts | Sec::Usar | Sec::Scripts | Sec::Jobs => "EXECUÇÃO",
            Sec::Sessoes | Sec::Console => "WORKSPACE",
        }
    }
    /// Seções sem lista própria: apontam para o msfconsole (Console abre com Enter).
    pub fn needs_engine(self) -> bool {
        matches!(self, Sec::Jobs | Sec::Sessoes | Sec::Console)
    }
    pub fn is_list(self) -> bool {
        matches!(self, Sec::Busca | Sec::Favoritos)
    }
    /// Seções com terceira coluna.
    pub fn has_detail(self) -> bool {
        !self.needs_engine() && self != Sec::Inicio
    }
}

/// Coluna em foco. A ordem é a da tela: → entra, ← volta.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug, Default)]
pub enum Focus {
    Rail,
    #[default]
    Main,
    Detail,
}

/// O que está sendo digitado.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    Query,
    Field,
    Note,
    Palette,
    NewHost,
    NewWorkspace,
    NewScript,
    ScriptSave,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Overlay {
    Filters,
    Menu,
    Palette,
    Help,
    Workspaces,
    ScriptName,
}

/// Destino da janela "Ir para".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dest {
    Section(usize),
    Workspace(usize),
    Theme(usize),
    Module(usize),
}

/// Região clicável registrada a cada quadro. A última desenhada fica por cima.
#[derive(Clone, Copy, Debug)]
pub enum Hit {
    Section(usize),
    Row(usize),
    Detail,
    DetailTab(usize),
    DetailRow(usize),
    FilterRow(usize),
    MenuRow(usize),
    PaletteRow(usize),
    WorkspaceRow(usize),
    Key(KeyCode),
    /// Fora da janela aberta: fecha.
    Close,
    /// Dentro da janela, sem ação.
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host {
    pub ws: String,
    pub addr: String,
    pub name: String,
    pub os: String,
}

/// Uma ação do momento: alimenta o rodapé e o menu do Espaço.
#[derive(Clone, Copy, Debug)]
pub struct Action {
    pub key: &'static str,
    pub code: KeyCode,
    pub what: &'static str,
}

/// Os cinco filtros da tela de Busca, cada um com um ciclo de opções.
pub const FILTERS: [&str; 5] = ["Tipo", "Plataforma", "Rank", "Check", "Ano"];
pub const ORDERS: [&str; 4] = ["relevância", "nome", "ano", "rank"];
pub const INFO_TABS: [&str; 5] = ["Info", "Options", "Targets", "Refs", "Nota"];
pub const USAR_TABS: [&str; 4] = ["Payload", "Target", "Advanced", "Info"];
const NOTE_TAB: usize = 4;
const RECENT_MAX: usize = 20;

type VisKey = (
    bool,
    String,
    [usize; 5],
    usize,
    usize,
    Vec<String>,
    Vec<String>,
);

#[derive(Default)]
pub struct App {
    pub modules: Vec<Module>,
    pub store: Store,
    pub favs: Vec<String>,

    pub sec: Sec,
    pub foc: Focus,
    /// Por onde se chegou aqui; o Esc desfaz.
    hist: Vec<(Sec, Focus)>,
    pub theme: Theme,
    pub zoom: bool,
    /// As seções estão no menu do topo (e não no trilho); o desenho atualiza a cada quadro.
    pub menu: bool,
    /// Quadros de animação já passados.
    pub tick: usize,

    pub query: String,
    /// Índice de cada filtro em suas opções (0 = "todos").
    pub filters: [usize; 5],
    pub filter_cursor: usize,
    pub order: usize,

    /// Linha escolhida e rolagem da lista, por seção.
    pub sel: [usize; 9],
    pub off: [usize; 9],
    pub info_tab: usize,
    pub usar_tab: usize,
    pub detail_scroll: usize,

    /// Módulo escolhido para a tela Usar (fullname).
    pub chosen: Option<String>,
    pub opt_rows: Vec<OptRow>,
    /// Formulários já preenchidos, por módulo.
    saved: HashMap<String, Vec<OptRow>>,
    pub payload_cursor: usize,
    pub target_cursor: usize,
    pub target: Option<usize>,

    pub setg: Vec<(String, String)>,
    pub notes: Vec<(String, String)>,
    pub recents: Vec<String>,
    pub scripts: Vec<(String, String)>,
    pub hosts: Vec<Host>,
    pub workspaces: Vec<String>,
    pub ws: usize,
    /// Endereços marcados para o RHOSTS.
    pub marks: Vec<String>,

    pub edit: Option<Edit>,
    pub input: String,
    pub overlay: Option<Overlay>,
    pub overlay_cursor: usize,
    pub palette: Vec<Dest>,

    status: Option<(String, Instant)>,
    /// Texto que o laço principal deve pôr na área de transferência.
    pub clip: Option<String>,
    /// Comandos a rodar no msfconsole; o loop principal suspende a TUI e abre o console.
    /// `Some(vazio)` abre o console pelado.
    pub launch: Option<Vec<String>>,
    pub hits: Vec<(Rect, Hit)>,
    pub should_quit: bool,
    vis: RefCell<Option<(VisKey, Rc<Vec<usize>>)>>,

    /// Cliente do msfrpcd (a mesma instância viva do framework). Conecta preguiçosamente.
    pub client: Option<Arc<rpc::Client>>,
    /// Conexão em curso numa thread (subir o daemon pode demorar); não trava a UI.
    rpc_pending: Option<std::sync::mpsc::Receiver<Result<rpc::Client, String>>>,
    pub sessions: Vec<rpc::SessionRow>,
    pub jobs_live: Vec<rpc::JobRow>,
    /// Último erro de RPC; enquanto setado, o loop não fica retentando sozinho.
    pub rpc_err: Option<String>,
    last_rpc_tick: usize,
}

fn clamp_move(cur: usize, d: isize, len: usize) -> usize {
    cur.saturating_add_signed(d).min(len.saturating_sub(1))
}

impl App {
    pub fn new(cache_json: &str, dir: Option<PathBuf>) -> App {
        let store = Store { dir };
        let pairs = |f: &str| -> Vec<(String, String)> {
            store
                .rows(f)
                .into_iter()
                .filter_map(|r| Some((r.first()?.clone(), r.get(1)?.clone())))
                .collect()
        };
        let firsts = |f: &str| -> Vec<String> {
            store
                .rows(f)
                .into_iter()
                .filter_map(|r| r.into_iter().next())
                .collect()
        };
        let hosts: Vec<Host> = store
            .rows(store::HOSTS)
            .into_iter()
            .filter_map(|r| {
                let col = |i: usize| r.get(i).cloned().unwrap_or_default();
                (r.len() >= 2).then(|| Host {
                    ws: col(0),
                    addr: col(1),
                    name: col(2),
                    os: col(3),
                })
            })
            .collect();
        let mut workspaces = vec!["default".to_string()];
        for w in firsts(store::WORKSPACES)
            .into_iter()
            .chain(hosts.iter().map(|h| h.ws.clone()))
        {
            if !workspaces.contains(&w) {
                workspaces.push(w);
            }
        }
        let prefs = pairs(store::PREFS);
        let pref = |k: &str| prefs.iter().find(|p| p.0 == k).map(|p| p.1.as_str());
        let mut theme = Theme::from_env();
        theme.pal = pref("tema")
            .and_then(|t| THEMES.iter().position(|x| *x == t))
            .unwrap_or(0);
        let ws = pref("workspace")
            .and_then(|w| workspaces.iter().position(|x| x == w))
            .unwrap_or(0);

        App {
            modules: catalog::load_cache(cache_json),
            favs: store
                .dir
                .as_deref()
                .map(favorites::load)
                .unwrap_or_default(),
            setg: pairs(store::SETG),
            notes: pairs(store::NOTES),
            recents: firsts(store::RECENTS),
            scripts: store.scripts(),
            theme,
            hosts,
            workspaces,
            ws,
            store,
            ..Default::default()
        }
    }

    // ---- mensagens e disco ----

    pub fn say(&mut self, s: impl Into<String>) {
        self.status = Some((s.into(), Instant::now()));
    }

    /// Mensagem do rodapé, enquanto for recente.
    pub fn status(&self) -> Option<&str> {
        self.status
            .as_ref()
            .filter(|(_, at)| at.elapsed() < Duration::from_secs(4))
            .map(|(s, _)| s.as_str())
    }

    fn save(&mut self, file: &str, rows: Vec<Vec<String>>) {
        if let Err(e) = self.store.save(file, &rows) {
            self.say(format!("Não deu para salvar {file}: {e}"));
        }
    }

    fn save_pairs(&mut self, file: &str, pairs: &[(String, String)]) {
        let rows = pairs
            .iter()
            .map(|(a, b)| vec![a.clone(), b.clone()])
            .collect();
        self.save(file, rows);
    }

    fn save_prefs(&mut self) {
        let p = [
            ("tema".to_string(), THEMES[self.theme.pal].to_string()),
            ("workspace".to_string(), self.workspace().to_string()),
        ];
        self.save_pairs(store::PREFS, &p);
    }

    fn save_hosts(&mut self) {
        let rows = self
            .hosts
            .iter()
            .map(|h| vec![h.ws.clone(), h.addr.clone(), h.name.clone(), h.os.clone()])
            .collect();
        self.save(store::HOSTS, rows);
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
        self.top();
    }

    /// Volta a lista ao começo.
    fn top(&mut self) {
        let i = self.sec_index();
        self.sel[i] = 0;
        self.off[i] = 0;
        self.detail_scroll = 0;
    }

    pub fn clear_filters(&mut self) {
        self.query.clear();
        self.clear_filter_values();
    }

    /// Limpa só os valores dos filtros, mantendo a busca (usado no painel).
    pub fn clear_filter_values(&mut self) {
        self.filters = [0; 5];
        self.top();
    }

    // ---- lista visível ----

    /// Índices (em `modules`) que a lista mostra, já filtrados e ordenados.
    /// Guarda o último resultado: são milhares de módulos e o quadro se repete.
    pub fn visible(&self) -> Rc<Vec<usize>> {
        let fav = self.sec == Sec::Favoritos;
        let key: VisKey = (
            fav,
            self.query.clone(),
            self.filters,
            self.order,
            self.modules.len(),
            if fav { self.favs.clone() } else { Vec::new() },
            self.recents.clone(),
        );
        if let Some((k, v)) = &*self.vis.borrow()
            && *k == key
        {
            return v.clone();
        }
        let mut v = search::search(&self.modules, &self.query, &self.active_filters());
        let m = &self.modules;
        if fav {
            v.retain(|&i| self.favs.contains(&m[i].fullname));
        }
        match self.order {
            // sem busca, a relevância é o uso: recentes primeiro
            0 if self.query.trim().is_empty() => v.sort_by_key(|&i| {
                self.recents
                    .iter()
                    .position(|r| *r == m[i].fullname)
                    .unwrap_or(usize::MAX)
            }),
            1 => v.sort_by(|&a, &b| m[a].fullname.cmp(&m[b].fullname)),
            2 => v.sort_by_key(|&i| std::cmp::Reverse(m[i].year)),
            3 => v.sort_by_key(|&i| std::cmp::Reverse(m[i].rank)),
            _ => {}
        }
        let v = Rc::new(v);
        *self.vis.borrow_mut() = Some((key, v.clone()));
        v
    }

    fn find(&self, fullname: &str) -> Option<usize> {
        self.modules.iter().position(|m| m.fullname == fullname)
    }

    /// Módulos usados há pouco que ainda existem no catálogo.
    pub fn recent_modules(&self) -> Vec<usize> {
        self.recents
            .iter()
            .filter_map(|r| self.find(r))
            .take(5)
            .collect()
    }

    /// O módulo em destaque na seção atual.
    pub fn current(&self) -> Option<&Module> {
        let i = match self.sec {
            Sec::Busca | Sec::Favoritos => *self.visible().get(self.cursor())?,
            Sec::Inicio => *self.recent_modules().get(self.cursor())?,
            Sec::Usar => return self.usar_module(),
            _ => return None,
        };
        self.modules.get(i)
    }

    pub fn is_fav(&self, fullname: &str) -> bool {
        self.favs.iter().any(|f| f == fullname)
    }

    pub fn toggle_fav(&mut self) {
        let Some(name) = self.current().map(|m| m.fullname.clone()) else {
            return;
        };
        let Some(dir) = self.store.dir.as_deref() else {
            self.say("Sem pasta Documentos para salvar favoritos.");
            return;
        };
        match favorites::toggle(dir, &name) {
            Ok(on) => {
                self.favs = favorites::load(dir);
                self.say(if on {
                    format!("★ {name} nos favoritos")
                } else {
                    format!("{name} saiu dos favoritos")
                });
            }
            Err(e) => self.say(format!("Não deu para salvar o favorito: {e}")),
        }
    }

    pub fn note(&self, fullname: &str) -> Option<&str> {
        self.notes
            .iter()
            .find(|n| n.0 == fullname)
            .map(|n| n.1.as_str())
    }

    fn set_note(&mut self, text: String) {
        let Some(name) = self.current().map(|m| m.fullname.clone()) else {
            return;
        };
        self.notes.retain(|n| n.0 != name);
        if !text.trim().is_empty() {
            self.notes.push((name, text));
        }
        let n = self.notes.clone();
        self.save_pairs(store::NOTES, &n);
    }

    // ---- workspace e hosts ----

    pub fn workspace(&self) -> &str {
        self.workspaces
            .get(self.ws)
            .map_or("default", String::as_str)
    }

    pub fn ws_hosts(&self) -> Vec<&Host> {
        let ws = self.workspace();
        self.hosts.iter().filter(|h| h.ws == ws).collect()
    }

    pub fn current_host(&self) -> Option<&Host> {
        self.ws_hosts().get(self.sel[Sec::Hosts.index()]).copied()
    }

    fn set_workspace(&mut self, i: usize) {
        if i >= self.workspaces.len() {
            return;
        }
        self.ws = i;
        self.marks.clear();
        self.sel[Sec::Hosts.index()] = 0;
        self.off[Sec::Hosts.index()] = 0;
        self.detail_scroll = 0;
        self.save_prefs();
        self.say(format!("Workspace: {}", self.workspace()));
    }

    /// `endereço nome sistema`; só o endereço é obrigatório.
    fn add_host(&mut self, line: &str) {
        let mut parts = line.split_whitespace();
        let Some(addr) = parts.next().map(String::from) else {
            return;
        };
        let ws = self.workspace().to_string();
        if self.hosts.iter().any(|h| h.ws == ws && h.addr == addr) {
            self.say(format!("{addr} já está em {ws}"));
            return;
        }
        let name = parts.next().unwrap_or("").to_string();
        let os = parts.collect::<Vec<_>>().join(" ");
        self.say(format!("{addr} entrou em {ws}"));
        self.hosts.push(Host { ws, addr, name, os });
        self.sel[Sec::Hosts.index()] = self.ws_hosts().len() - 1;
        self.save_hosts();
    }

    fn remove_host(&mut self) {
        let Some(h) = self.current_host().cloned() else {
            return;
        };
        self.hosts.retain(|x| *x != h);
        self.marks.retain(|m| *m != h.addr);
        self.sel[Sec::Hosts.index()] =
            self.sel[Sec::Hosts.index()].min(self.ws_hosts().len().saturating_sub(1));
        self.foc = Focus::Main;
        self.save_hosts();
        self.say(format!("{} saiu de {}", h.addr, h.ws));
    }

    fn mark(&mut self, all: bool) {
        if all {
            let every: Vec<String> = self.ws_hosts().iter().map(|h| h.addr.clone()).collect();
            self.marks = if self.marks.len() == every.len() {
                Vec::new()
            } else {
                every
            };
        } else if let Some(a) = self.current_host().map(|h| h.addr.clone()) {
            match self.marks.iter().position(|m| *m == a) {
                Some(i) => {
                    self.marks.remove(i);
                }
                None => self.marks.push(a),
            }
        }
        let v = self.marks.join(" ");
        self.set_field("RHOSTS", &v);
        self.say(if v.is_empty() {
            "RHOSTS vazio".into()
        } else {
            format!("RHOSTS => {v}")
        });
    }

    // ---- tela Usar ----

    pub fn usar_module(&self) -> Option<&Module> {
        let full = self.chosen.as_ref()?;
        self.modules.iter().find(|m| &m.fullname == full)
    }

    fn set_field(&mut self, name: &str, value: &str) {
        for r in &mut self.opt_rows {
            if let OptRow::Field(f) = r
                && f.name == name
            {
                f.value = value.to_string();
            }
        }
    }

    pub fn is_setg(&self, f: &OptField) -> bool {
        self.setg.iter().any(|g| g.0 == f.name && g.1 == f.value)
    }

    /// Leva o módulo para Usar. O que já foi preenchido nele volta; senão valem
    /// os padrões, depois o `setg`. Hosts marcados sempre viram o RHOSTS.
    pub fn use_module(&mut self, fullname: &str) {
        let Some(i) = self.find(fullname) else { return };
        if let Some(old) = self.chosen.take() {
            self.saved.insert(old, std::mem::take(&mut self.opt_rows));
        }
        self.chosen = Some(fullname.to_string());
        self.opt_rows = match self.saved.get(fullname) {
            Some(rows) => rows.clone(),
            None => {
                let mut rows = options::build(&self.modules[i]);
                for r in &mut rows {
                    if let OptRow::Field(f) = r
                        && let Some(g) = self.setg.iter().find(|g| g.0 == f.name)
                    {
                        f.value = g.1.clone();
                    }
                }
                rows
            }
        };
        if !self.marks.is_empty() {
            let v = self.marks.join(" ");
            self.set_field("RHOSTS", &v);
        }
        self.sel[Sec::Usar.index()] = 0;
        self.off[Sec::Usar.index()] = 0;
        self.usar_tab = 0;
        self.payload_cursor = 0;
        self.target_cursor = 0;
        self.target = None;
        self.recents.retain(|r| r != fullname);
        self.recents.insert(0, fullname.to_string());
        self.recents.truncate(RECENT_MAX);
        let rows = self.recents.iter().map(|r| vec![r.clone()]).collect();
        self.save(store::RECENTS, rows);
        self.go(Sec::Usar, Focus::Main);
    }

    pub fn fields(&self) -> impl Iterator<Item = &OptField> {
        self.opt_rows.iter().filter_map(|r| match r {
            OptRow::Field(f) => Some(f),
            OptRow::Group(_) => None,
        })
    }

    pub fn current_field(&self) -> Option<&OptField> {
        self.fields().nth(self.sel[Sec::Usar.index()])
    }

    fn current_field_mut(&mut self) -> Option<&mut OptField> {
        let n = self.sel[Sec::Usar.index()];
        self.opt_rows
            .iter_mut()
            .filter_map(|r| match r {
                OptRow::Field(f) => Some(f),
                OptRow::Group(_) => None,
            })
            .nth(n)
    }

    pub fn current_payload(&self) -> Option<&str> {
        self.fields().find(|f| f.payload).map(|f| f.value.as_str())
    }

    /// Payloads oferecidos, vazio quando o módulo não usa um.
    pub fn payloads(&self) -> Vec<String> {
        match self.usar_module() {
            Some(m) if self.current_payload().is_some() => options::payload_choices(m),
            _ => Vec::new(),
        }
    }

    pub fn commands(&self) -> Vec<String> {
        self.usar_module()
            .map(|m| options::commands(m, &self.opt_rows, self.target))
            .unwrap_or_default()
    }

    /// Aplica o payload ou o target sob o cursor da terceira coluna.
    fn pick_detail(&mut self) {
        match self.usar_tab {
            0 => {
                if let Some(p) = self.payloads().get(self.payload_cursor).cloned() {
                    self.set_field("PAYLOAD", &p);
                    self.say(format!("PAYLOAD => {p}"));
                }
            }
            1 => {
                let n = self.usar_module().map_or(0, |m| m.targets.len());
                if self.target_cursor < n {
                    // escolher de novo o mesmo volta ao automático
                    self.target =
                        (self.target != Some(self.target_cursor)).then_some(self.target_cursor);
                    self.say(match self.target {
                        Some(t) => format!("TARGET => {t}"),
                        None => "TARGET no padrão do módulo".into(),
                    });
                }
            }
            _ => {}
        }
    }

    fn toggle_setg(&mut self) {
        let Some(f) = self.current_field().cloned() else {
            return;
        };
        let was = self.is_setg(&f);
        self.setg.retain(|g| g.0 != f.name);
        if was || f.value.trim().is_empty() {
            self.say(format!("unsetg {}", f.name));
        } else {
            self.say(format!("setg {} => {}", f.name, f.value));
            self.setg.push((f.name, f.value));
        }
        let g = self.setg.clone();
        self.save_pairs(store::SETG, &g);
    }

    /// `check` e `run` dependem do motor; aqui só apontam o que falta.
    /// Manda o `use/set/run` (ou `check`) para um msfconsole de verdade. O loop principal
    /// suspende a TUI, abre o console e volta quando o usuário sai dele.
    fn launch_console(&mut self, run: bool) {
        if self.chosen.is_none() {
            return;
        }
        if let Some(miss) = options::missing_required(&self.opt_rows).first().cloned() {
            let at = self.fields().position(|f| f.name == miss);
            self.sel[Sec::Usar.index()] = at.unwrap_or(0);
            self.foc = Focus::Main;
            self.say(format!("Falta preencher {miss}"));
            return;
        }
        let mut cmds = self.commands();
        if !run {
            cmds.pop(); // troca o run final por check
            cmds.push("check".into());
        }
        self.launch = Some(cmds);
    }

    // ---- scripts ----

    /// Nome sugerido no modal: o fim do nome do módulo + `.rc`.
    fn suggested_script_name(&self) -> String {
        self.chosen
            .as_deref()
            .and_then(|m| m.rsplit('/').next())
            .map(|s| format!("{s}.rc"))
            .unwrap_or_else(|| "rascunho.rc".into())
    }

    fn write_script(&mut self, name: &str, text: &str) {
        if let Err(e) = self.store.append_script(name, text) {
            self.say(format!("Não deu para gravar {name}: {e}"));
            return;
        }
        if self.store.dir.is_some() {
            self.scripts = self.store.scripts();
        } else if let Some(s) = self.scripts.iter_mut().find(|s| s.0 == name) {
            s.1.push_str(text);
        } else {
            self.scripts.push((name.into(), text.into()));
        }
        self.sel[Sec::Scripts.index()] = self.scripts.iter().position(|s| s.0 == name).unwrap_or(0);
        self.say(if text.is_empty() {
            format!("Script {name} criado")
        } else {
            format!("Comandos acrescentados a {name}")
        });
    }

    /// Roda o `.rc` selecionado num msfconsole de verdade (mesmo fluxo do Shift+R na Usar).
    fn launch_script(&mut self) {
        match self.scripts.get(self.sel[Sec::Scripts.index()]) {
            Some((_, body)) if !body.trim().is_empty() => {
                let cmds = body.lines().map(String::from).collect();
                self.launch = Some(cmds);
            }
            Some(_) => self.say("Script vazio"),
            None => {}
        }
    }

    /// A linha de shell que roda o script escolhido.
    pub fn script_command(&self) -> Option<String> {
        let name = &self.scripts.get(self.sel[Sec::Scripts.index()])?.0;
        let path = self
            .store
            .scripts_dir()
            .map_or_else(|| PathBuf::from(name), |d| d.join(name));
        let quoted = path.to_string_lossy().replace('\'', "'\\''");
        Some(format!("msfconsole -q -r '{quoted}'"))
    }

    // ---- navegação ----

    pub fn sec_index(&self) -> usize {
        Sec::ALL.iter().position(|&s| s == self.sec).unwrap_or(0)
    }

    /// Linha escolhida da seção atual.
    pub fn cursor(&self) -> usize {
        self.sel[self.sec_index()]
    }

    // ---- RPC (msfrpcd) ----

    /// Começa a conectar numa thread, se ainda não há cliente nem tentativa/erro.
    /// Subir o daemon pode levar dezenas de segundos; por isso fora do loop da UI.
    fn start_connect(&mut self) {
        if self.client.is_some() || self.rpc_pending.is_some() || self.rpc_err.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(rpc::Client::connect_or_start().map_err(|e| e.to_string()));
        });
        self.rpc_pending = Some(rx);
        self.say("conectando ao msfrpcd…");
    }

    /// Recolhe o resultado da thread de conexão, se já chegou.
    fn poll_connect(&mut self) {
        let Some(rx) = &self.rpc_pending else { return };
        match rx.try_recv() {
            Ok(Ok(c)) => {
                self.client = Some(Arc::new(c));
                self.rpc_pending = None;
                self.say("conectado ao msfrpcd");
                self.refresh_rpc();
            }
            Ok(Err(e)) => {
                self.rpc_pending = None;
                self.rpc_err = Some(e.clone());
                self.say(e);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => self.rpc_pending = None,
        }
    }

    /// Puxa sessões e jobs vivos do daemon (rápido em localhost).
    fn refresh_rpc(&mut self) {
        let Some(c) = self.client.as_ref() else { return };
        let (s, j) = (c.sessions(), c.jobs());
        match s {
            Ok(v) => self.sessions = v,
            Err(e) => self.rpc_err = Some(e.to_string()),
        }
        match j {
            Ok(v) => self.jobs_live = v,
            Err(e) => self.rpc_err = Some(e.to_string()),
        }
        self.last_rpc_tick = self.tick;
    }

    /// Chamado a cada quadro pelo loop: mantém as listas vivas quando estão à vista.
    pub fn tick_rpc(&mut self) {
        self.poll_connect();
        if !matches!(self.sec, Sec::Sessoes | Sec::Jobs) {
            return;
        }
        if self.client.is_none() {
            self.start_connect();
            return;
        }
        // a cada ~2s (10 ticks de 200ms)
        if self.tick.wrapping_sub(self.last_rpc_tick) >= 10 {
            self.refresh_rpc();
        }
    }

    /// 'r' nas abas vivas: limpa o erro e tenta de novo.
    fn force_rpc_refresh(&mut self) {
        self.rpc_err = None;
        if self.client.is_some() {
            self.refresh_rpc();
            self.say("atualizado");
        } else {
            self.start_connect();
        }
    }

    /// 'k'/'d' nas abas vivas: encerra o job/sessão selecionado via RPC, sem sair da TUI.
    fn kill_selected(&mut self) {
        let Some(c) = self.client.clone() else {
            self.say("sem conexão com o msfrpcd");
            return;
        };
        let cur = self.cursor();
        let done = match self.sec {
            Sec::Jobs => self
                .jobs_live
                .get(cur)
                .map(|j| (c.job_stop(&j.id), "job".to_string())),
            Sec::Sessoes => self
                .sessions
                .get(cur)
                .map(|s| (c.session_stop(&s.id), "sessão".to_string())),
            _ => None,
        };
        if let Some((res, what)) = done {
            match res {
                Ok(()) => {
                    self.say(format!("Encerrei {what}"));
                    self.refresh_rpc();
                }
                Err(e) => self.say(format!("Falhou: {e}")),
            }
        }
    }

    /// Quantas linhas a coluna principal da seção tem.
    pub fn rows_len(&self) -> usize {
        match self.sec {
            Sec::Inicio => self.recent_modules().len(),
            Sec::Busca | Sec::Favoritos => self.visible().len(),
            Sec::Usar => self.fields().count(),
            Sec::Scripts => self.scripts.len(),
            Sec::Hosts => self.ws_hosts().len(),
            Sec::Sessoes => self.sessions.len(),
            Sec::Jobs => self.jobs_live.len(),
            _ => 0,
        }
    }

    /// Há o que mostrar na terceira coluna?
    fn can_detail(&self) -> bool {
        match self.sec {
            Sec::Usar => self.chosen.is_some(),
            s => s.has_detail() && self.rows_len() > 0,
        }
    }

    /// Salto que o Esc desfaz.
    fn go(&mut self, sec: Sec, foc: Focus) {
        if sec != self.sec && self.foc != Focus::Rail {
            self.hist.push((self.sec, self.foc));
        }
        self.sec = sec;
        self.foc = foc;
        self.detail_scroll = 0;
    }

    /// Salto direto: esquece o caminho.
    pub fn go_section(&mut self, i: usize) {
        if let Some(&s) = Sec::ALL.get(i) {
            self.hist.clear();
            self.sec = s;
            self.foc = Focus::Main;
            self.detail_scroll = 0;
        }
    }

    fn back(&mut self) {
        self.detail_scroll = 0;
        match self.foc {
            Focus::Detail => self.foc = Focus::Main,
            Focus::Main => match self.hist.pop() {
                Some((s, f)) => (self.sec, self.foc) = (s, f),
                None => self.foc = Focus::Rail,
            },
            Focus::Rail => {}
        }
    }

    fn open_module(&mut self, i: usize) {
        let full = self.modules[i].fullname.clone();
        self.clear_filters();
        self.go(Sec::Busca, Focus::Detail);
        self.info_tab = 0;
        self.sel[Sec::Busca.index()] = self
            .visible()
            .iter()
            .position(|&v| self.modules[v].fullname == full)
            .unwrap_or(0);
    }

    fn enter(&mut self) {
        match (self.foc, self.sec) {
            (Focus::Rail, _) => {
                self.foc = Focus::Main;
                self.hist.clear();
            }
            (_, Sec::Inicio) => {
                if let Some(&i) = self.recent_modules().get(self.cursor()) {
                    self.open_module(i);
                }
            }
            (Focus::Main, Sec::Usar) => {
                if self.current_field().is_some_and(|f| f.payload) {
                    self.usar_tab = 0;
                    self.foc = Focus::Detail;
                } else if self.current_field().is_some() {
                    self.start_edit(Edit::Field);
                } else if self.chosen.is_none() {
                    self.go_section(1);
                }
            }
            (_, Sec::Console) => self.launch = Some(Vec::new()),
            (Focus::Main, Sec::Sessoes) => {
                if let Some(s) = self.sessions.get(self.cursor()) {
                    self.launch = Some(vec![format!("sessions -i {}", s.id)]);
                }
            }
            (_, Sec::Jobs) => {} // jobs não são interativos; 'k' encerra, 'r' atualiza
            (Focus::Main, Sec::Hosts) if self.rows_len() == 0 => self.start_edit(Edit::NewHost),
            (Focus::Main, Sec::Scripts) if self.rows_len() == 0 => self.start_edit(Edit::NewScript),
            (Focus::Main, _) => {
                if self.can_detail() {
                    self.foc = Focus::Detail;
                    self.detail_scroll = 0;
                }
            }
            (Focus::Detail, Sec::Busca | Sec::Favoritos) => {
                if let Some(f) = self.current().map(|m| m.fullname.clone()) {
                    self.use_module(&f);
                }
            }
            (Focus::Detail, Sec::Usar) => self.pick_detail(),
            (Focus::Detail, Sec::Hosts) => self.mark(false),
            (Focus::Detail, Sec::Scripts) => self.copy_script(),
            _ => {}
        }
    }

    fn move_by(&mut self, d: isize) {
        let i = self.sec_index();
        match self.foc {
            Focus::Rail => {
                self.sec = Sec::ALL[clamp_move(i, d, Sec::ALL.len())];
                self.detail_scroll = 0;
            }
            Focus::Detail if self.sec == Sec::Usar && self.usar_tab == 0 => {
                self.payload_cursor = clamp_move(self.payload_cursor, d, self.payloads().len());
            }
            Focus::Detail if self.sec == Sec::Usar && self.usar_tab == 1 => {
                let n = self.usar_module().map_or(0, |m| m.targets.len());
                self.target_cursor = clamp_move(self.target_cursor, d, n);
            }
            // o desenho corta o excesso
            Focus::Detail => self.detail_scroll = self.detail_scroll.saturating_add_signed(d),
            Focus::Main => {
                self.sel[i] = clamp_move(self.sel[i], d, self.rows_len());
                self.detail_scroll = 0;
            }
        }
    }

    /// Roda do mouse: move o que está em foco.
    pub fn wheel(&mut self, d: isize) {
        match self.overlay {
            None => self.move_by(d),
            Some(_) => self.overlay_move(d),
        }
    }

    fn turn_tab(&mut self, d: isize) {
        let (t, n) = if self.sec == Sec::Usar {
            (&mut self.usar_tab, USAR_TABS.len())
        } else {
            (&mut self.info_tab, INFO_TABS.len())
        };
        *t = (*t as isize + d).rem_euclid(n as isize) as usize;
        self.detail_scroll = 0;
    }

    fn copy(&mut self) {
        let c = self.commands();
        if !c.is_empty() {
            self.clip = Some(c.join("\n") + "\n");
        }
    }

    fn copy_script(&mut self) {
        self.clip = self.script_command();
    }

    fn next_theme(&mut self) {
        self.set_theme((self.theme.pal + 1) % THEMES.len());
    }

    fn set_theme(&mut self, i: usize) {
        self.theme.pal = i;
        self.save_prefs();
        self.say(format!("Tema {}", THEMES[i]));
    }

    // ---- ações do momento ----

    /// O que dá para fazer agora, na ordem do rodapé.
    pub fn actions(&self) -> Vec<Action> {
        let ch = KeyCode::Char;
        let mut v: Vec<Action> = Vec::new();
        let mut add = |key, code, what| v.push(Action { key, code, what });
        let main = self.foc == Focus::Main;
        let inside = self.foc != Focus::Rail;
        let what = match (self.foc, self.sec) {
            (Focus::Rail, _) => Some("abrir"),
            (_, Sec::Console) => Some("abrir o console do daemon"),
            (_, s) if s.needs_engine() => None,
            (Focus::Main, Sec::Usar) => match self.current_field() {
                Some(f) if f.payload => Some("escolher"),
                Some(_) => Some("editar"),
                None if self.chosen.is_none() => Some("ir à Busca"),
                None => None,
            },
            (Focus::Main, Sec::Hosts | Sec::Scripts) if self.rows_len() == 0 => Some("criar"),
            (Focus::Main, _) if self.rows_len() == 0 => None,
            (Focus::Main, Sec::Inicio) => Some("abrir"),
            (Focus::Main, _) => Some("detalhe"),
            (_, Sec::Usar) if self.usar_tab < 2 => Some("aplicar"),
            (_, Sec::Usar) => None,
            (_, Sec::Hosts) => Some("marcar"),
            (_, Sec::Scripts) => Some("copiar"),
            _ => Some("usar"),
        };
        if let Some(w) = what {
            add("Enter", KeyCode::Enter, w);
        }
        if !inside && self.menu {
            add("←→", KeyCode::Right, "seção");
        }
        if inside {
            add("Esc", KeyCode::Esc, "voltar");
            match self.sec {
                Sec::Busca | Sec::Favoritos => {
                    add("/", ch('/'), "buscar");
                    if self.current().is_some() {
                        add("f", ch('f'), "favoritar");
                    }
                    add("t", ch('t'), "filtros");
                    add("x", ch('x'), "limpar");
                    add("o", ch('o'), "ordenar");
                    if self.current().is_some() {
                        add("n", ch('n'), "anotar");
                    }
                }
                Sec::Usar if self.chosen.is_some() => {
                    add("R", ch('R'), "rodar no console");
                    add("c", ch('c'), "check");
                    add("y", ch('y'), "copiar");
                    add("s", ch('s'), "pôr no script");
                    add("m", ch('m'), "alvos");
                    if main && self.current_field().is_some() {
                        add("p", ch('p'), "setg");
                    }
                    if main && self.current_field().is_some_and(|f| f.payload) {
                        add("e", ch('e'), "digitar payload");
                    }
                }
                Sec::Scripts => {
                    add("n", ch('n'), "novo script");
                    if !self.scripts.is_empty() {
                        add("R", ch('R'), "rodar no console");
                        add("y", ch('y'), "copiar linha");
                    }
                }
                Sec::Hosts => {
                    add("n", ch('n'), "novo host");
                    if self.current_host().is_some() {
                        add("m", ch('m'), "marcar");
                        add("a", ch('a'), "marcar todos");
                        add("d", ch('d'), "remover");
                    }
                }
                _ => {}
            }
            if self.foc == Focus::Detail && (self.sec.is_list() || self.sec == Sec::Usar) {
                add("[", ch('['), "aba anterior");
                add("]", ch(']'), "próxima aba");
            }
        }
        add("w", ch('w'), "workspace");
        add(":", ch(':'), "ir para");
        if inside && self.sec.has_detail() {
            add("z", ch('z'), if self.zoom { "dividir" } else { "ampliar" });
        }
        add("T", ch('T'), "tema");
        add("?", ch('?'), "ajuda");
        add("Espaço", ch(' '), "ações");
        add("q", ch('q'), "sair");
        v
    }

    /// Ações do menu: todas, menos abrir o próprio menu.
    pub fn menu(&self) -> Vec<Action> {
        let mut v = self.actions();
        v.retain(|a| a.code != KeyCode::Char(' '));
        v
    }

    // ---- janelas ----

    pub fn open(&mut self, o: Overlay) {
        self.overlay = Some(o);
        self.overlay_cursor = if o == Overlay::Workspaces { self.ws } else { 0 };
        if o == Overlay::Palette {
            self.start_edit(Edit::Palette);
            self.refresh_palette();
        }
        if o == Overlay::ScriptName {
            self.start_edit(Edit::ScriptSave);
        }
    }

    fn close(&mut self) {
        self.overlay = None;
        self.edit = None;
    }

    fn overlay_move(&mut self, d: isize) {
        match self.overlay {
            Some(Overlay::Filters) => {
                self.filter_cursor = clamp_move(self.filter_cursor, d, FILTERS.len())
            }
            Some(o) => {
                let n = match o {
                    Overlay::Menu => self.menu().len(),
                    Overlay::Palette => self.palette.len(),
                    Overlay::Workspaces => self.workspaces.len(),
                    _ => 1,
                };
                self.overlay_cursor = clamp_move(self.overlay_cursor, d, n);
            }
            None => {}
        }
    }

    /// Rótulo de um destino: categoria e nome.
    pub fn dest_label(&self, d: Dest) -> (&str, &str) {
        match d {
            Dest::Section(i) => ("seção", Sec::ALL[i].label()),
            Dest::Workspace(i) => ("workspace", &self.workspaces[i]),
            Dest::Theme(i) => ("tema", THEMES[i]),
            Dest::Module(i) => (&self.modules[i].mtype, &self.modules[i].fullname),
        }
    }

    fn refresh_palette(&mut self) {
        let q = self.input.trim().to_lowercase();
        let mut v: Vec<Dest> = (0..Sec::ALL.len())
            .map(Dest::Section)
            .chain((0..self.workspaces.len()).map(Dest::Workspace))
            .chain((0..THEMES.len()).map(Dest::Theme))
            .filter(|&d| self.dest_label(d).1.to_lowercase().contains(&q))
            .collect();
        if q.is_empty() {
            v.extend(self.recent_modules().into_iter().map(Dest::Module));
        } else {
            let hits = search::search(&self.modules, &q, &Filters::default());
            v.extend(hits.into_iter().take(200).map(Dest::Module));
        }
        self.palette = v;
        self.overlay_cursor = 0;
    }

    fn go_dest(&mut self) {
        let d = self.palette.get(self.overlay_cursor).copied();
        self.close();
        match d {
            Some(Dest::Section(i)) => self.go_section(i),
            Some(Dest::Workspace(i)) => self.set_workspace(i),
            Some(Dest::Theme(i)) => self.set_theme(i),
            Some(Dest::Module(i)) => self.open_module(i),
            None => {}
        }
    }

    fn run_menu(&mut self) {
        let a = self.menu().get(self.overlay_cursor).copied();
        self.close();
        if let Some(a) = a {
            self.normal_key(a.code);
        }
    }

    // ---- digitação ----

    fn start_edit(&mut self, e: Edit) {
        self.input = match e {
            Edit::Note => self
                .current()
                .and_then(|m| self.note(&m.fullname))
                .unwrap_or("")
                .to_string(),
            Edit::ScriptSave => self.suggested_script_name(),
            _ => String::new(),
        };
        self.edit = Some(e);
    }

    /// O texto que as teclas alteram agora.
    fn edit_buf(&mut self) -> Option<&mut String> {
        match self.edit? {
            Edit::Query => Some(&mut self.query),
            Edit::Field => self.current_field_mut().map(|f| &mut f.value),
            _ => Some(&mut self.input),
        }
    }

    fn typed(&mut self) {
        match self.edit {
            Some(Edit::Query) => self.top(),
            Some(Edit::Palette) => self.refresh_palette(),
            _ => {}
        }
    }

    fn commit(&mut self) {
        let text = std::mem::take(&mut self.input);
        match self.edit.take() {
            Some(Edit::Palette) => self.go_dest(),
            Some(Edit::Field) => {
                self.sel[Sec::Usar.index()] =
                    clamp_move(self.sel[Sec::Usar.index()], 1, self.fields().count());
            }
            Some(Edit::Note) => self.set_note(text),
            Some(Edit::NewHost) => self.add_host(&text),
            Some(Edit::NewScript) => match store::script_name(&text) {
                Some(n) => self.write_script(&n, ""),
                None => self.say("Nome de script vazio"),
            },
            Some(Edit::ScriptSave) => {
                if let Some(name) = store::script_name(&text) {
                    let body = self.commands().join("\n") + "\n";
                    self.write_script(&name, &body);
                } else {
                    self.say("Nome de script vazio");
                }
                self.overlay = None;
            }
            Some(Edit::NewWorkspace) => {
                let name = text.split_whitespace().collect::<Vec<_>>().join("-");
                self.close();
                if name.is_empty() {
                    return;
                }
                let i = match self.workspaces.iter().position(|w| *w == name) {
                    Some(i) => i,
                    None => {
                        self.workspaces.push(name);
                        let rows = self.workspaces.iter().map(|w| vec![w.clone()]).collect();
                        self.save(store::WORKSPACES, rows);
                        self.workspaces.len() - 1
                    }
                };
                self.set_workspace(i);
            }
            Some(Edit::Query) | None => {}
        }
    }

    fn edit_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('u') if ctrl => {
                if let Some(b) = self.edit_buf() {
                    b.clear();
                }
                self.typed();
            }
            KeyCode::Char(c) if !ctrl => {
                if let Some(b) = self.edit_buf() {
                    b.push(c);
                }
                self.typed();
            }
            _ if erases(&key) => {
                // Ctrl+W, Ctrl+Backspace e Alt+Backspace apagam a palavra
                let word = key.code == KeyCode::Char('w')
                    || key.code == KeyCode::Backspace && !key.modifiers.is_empty();
                if let Some(b) = self.edit_buf() {
                    if word {
                        let keep = b.trim_end().trim_end_matches(|c: char| !c.is_whitespace());
                        b.truncate(keep.len());
                    } else {
                        b.pop();
                    }
                }
                self.typed();
            }
            KeyCode::Up | KeyCode::Down => {
                let d = if key.code == KeyCode::Up { -1 } else { 1 };
                match self.edit {
                    Some(Edit::Palette) => self.overlay_move(d),
                    Some(Edit::Query) => self.move_by(d),
                    _ => {}
                }
            }
            KeyCode::Enter => self.commit(),
            KeyCode::Esc => self.close(),
            _ => {}
        }
    }

    // ---- teclado ----

    pub fn on_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            self.should_quit = true;
        } else if self.edit.is_some() {
            self.edit_key(key);
        } else if self.overlay.is_some() {
            self.overlay_key(key.code);
        } else if erases(&key)
            && self.sec.is_list()
            && self.foc == Focus::Main
            && !self.query.is_empty()
        {
            // apagar com a busca já confirmada volta a editar o texto
            self.start_edit(Edit::Query);
            self.edit_key(key);
        } else if ctrl {
            if key.code == KeyCode::Char('p') {
                self.open(Overlay::Palette);
            }
        } else {
            self.normal_key(key.code);
        }
    }

    fn overlay_key(&mut self, code: KeyCode) {
        let Some(o) = self.overlay else { return };
        match code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc => self.close(),
            KeyCode::Up | KeyCode::Char('k') => self.overlay_move(-1),
            KeyCode::Down | KeyCode::Char('j') => self.overlay_move(1),
            _ => match (o, code) {
                (Overlay::Filters, KeyCode::Left | KeyCode::Char('h')) => {
                    self.cycle_filter(self.filter_cursor, -1)
                }
                (Overlay::Filters, KeyCode::Right | KeyCode::Char('l')) => {
                    self.cycle_filter(self.filter_cursor, 1)
                }
                (Overlay::Filters, KeyCode::Char('x')) => self.clear_filter_values(),
                (Overlay::Filters, KeyCode::Enter | KeyCode::Char('t'))
                | (Overlay::Help, KeyCode::Enter | KeyCode::Char('?'))
                | (Overlay::Menu, KeyCode::Char(' '))
                | (Overlay::Workspaces, KeyCode::Char('w')) => self.close(),
                (Overlay::Workspaces, KeyCode::Enter) => {
                    let i = self.overlay_cursor;
                    self.close();
                    self.set_workspace(i);
                }
                (Overlay::Workspaces, KeyCode::Char('n')) => self.start_edit(Edit::NewWorkspace),
                (Overlay::Menu, KeyCode::Enter) => self.run_menu(),
                (Overlay::Menu, c) => {
                    if let Some(i) = self.menu().iter().position(|a| a.code == c) {
                        self.overlay_cursor = i;
                        self.run_menu();
                    }
                }
                _ => {}
            },
        }
    }

    /// Tecla fora de janelas e campos. Devolve true quando a tecla faz algo.
    fn normal_key(&mut self, code: KeyCode) -> bool {
        use KeyCode::*;
        let inside = self.foc != Focus::Rail;
        let list = inside && self.sec.is_list();
        let usar = inside && self.sec == Sec::Usar && self.chosen.is_some();
        let hosts = inside && self.sec == Sec::Hosts;
        let scripts = inside && self.sec == Sec::Scripts;
        let live = inside && matches!(self.sec, Sec::Sessoes | Sec::Jobs);
        let tabs = self.foc == Focus::Detail && (self.sec.is_list() || self.sec == Sec::Usar);
        let i = self.sec_index();
        // no menu do topo as seções ficam lado a lado e o conteúdo, embaixo
        let menu = self.menu && self.foc == Focus::Rail;
        match code {
            Left | Char('h') if menu => self.move_by(-1),
            Right | Char('l') if menu => self.move_by(1),
            Down | Char('j') if menu => self.enter(),
            Up | Char('k') if menu => {}
            Char('q') => self.should_quit = true,
            Up | Char('k') => self.move_by(-1),
            Down | Char('j') => self.move_by(1),
            PageUp => self.move_by(-10),
            PageDown => self.move_by(10),
            Home | Char('g') => self.move_by(-1_000_000),
            End | Char('G') => self.move_by(1_000_000),
            Enter => self.enter(),
            Esc | Left | Char('h') => self.back(),
            Right | Char('l') => match self.foc {
                Focus::Rail => self.enter(),
                Focus::Main if self.sec == Sec::Inicio => self.enter(),
                Focus::Main if self.can_detail() => {
                    self.foc = Focus::Detail;
                    self.detail_scroll = 0;
                }
                _ => return false,
            },
            Char(d @ '1'..='9') => self.go_section(d as usize - '1' as usize),
            Tab => self.go_section((i + 1) % Sec::ALL.len()),
            BackTab => self.go_section((i + Sec::ALL.len() - 1) % Sec::ALL.len()),
            Char('/') => {
                if !self.sec.is_list() {
                    self.go_section(1);
                }
                self.foc = Focus::Main;
                self.start_edit(Edit::Query);
            }
            Char(' ') => self.open(Overlay::Menu),
            Char(':') => self.open(Overlay::Palette),
            Char('?') => self.open(Overlay::Help),
            Char('w') => self.open(Overlay::Workspaces),
            Char('T') => self.next_theme(),
            Char('z') if inside && self.sec.has_detail() => self.zoom = !self.zoom,
            Char('[') if tabs => self.turn_tab(-1),
            Char(']') if tabs => self.turn_tab(1),

            Char('f') if list => self.toggle_fav(),
            Char('t') if list => self.open(Overlay::Filters),
            Char('x') if list => {
                self.clear_filters();
                self.foc = Focus::Main;
            }
            Char('o') if list => {
                self.order = (self.order + 1) % ORDERS.len();
                self.top();
                self.say(format!("Ordem: {}", ORDERS[self.order]));
            }
            Char('n') if list && self.current().is_some() => {
                self.foc = Focus::Detail;
                self.info_tab = NOTE_TAB;
                self.start_edit(Edit::Note);
            }

            Char('y') if usar => self.copy(),
            Char('s') if usar => self.open(Overlay::ScriptName),
            Char('m') if usar => self.go(Sec::Hosts, Focus::Main),
            Char('p') if usar && self.foc == Focus::Main => self.toggle_setg(),
            Char('e') if usar && self.foc == Focus::Main && self.current_field().is_some() => {
                self.start_edit(Edit::Field)
            }
            Char('r' | 'R') if usar => self.launch_console(true),
            Char('c') if usar => self.launch_console(false),

            Char('n') if scripts => self.start_edit(Edit::NewScript),
            Char('r' | 'R') if scripts => self.launch_script(),
            Char('y') if scripts => self.copy_script(),

            Char('r' | 'R') if live => self.force_rpc_refresh(),
            Char('d') if live => self.kill_selected(),

            Char('n') if hosts => self.start_edit(Edit::NewHost),
            Char('m') if hosts => self.mark(false),
            Char('a') if hosts => self.mark(true),
            Char('d') if hosts => self.remove_host(),
            _ => return false,
        }
        true
    }

    // ---- mouse ----

    pub fn on_hit(&mut self, hit: Hit) {
        // clicar fora de um campo confirma o que foi digitado nele
        if matches!(self.edit, Some(Edit::Query | Edit::Field)) {
            self.edit = None;
        }
        match hit {
            Hit::Section(i) => self.go_section(i),
            Hit::Row(n) => {
                let i = self.sec_index();
                if self.sel[i] == n && self.foc == Focus::Main {
                    self.enter();
                } else {
                    self.sel[i] = n;
                    self.foc = Focus::Main;
                    self.detail_scroll = 0;
                }
            }
            Hit::Detail => {
                if self.can_detail() {
                    self.foc = Focus::Detail;
                }
            }
            Hit::DetailTab(i) => {
                if self.sec == Sec::Usar {
                    self.usar_tab = i;
                } else {
                    self.info_tab = i;
                }
                self.foc = Focus::Detail;
                self.detail_scroll = 0;
            }
            Hit::DetailRow(i) => {
                self.foc = Focus::Detail;
                if self.usar_tab == 0 {
                    self.payload_cursor = i;
                } else {
                    self.target_cursor = i;
                }
                self.pick_detail();
            }
            Hit::FilterRow(k) => {
                self.filter_cursor = k;
                self.cycle_filter(k, 1);
            }
            Hit::MenuRow(i) => {
                self.overlay_cursor = i;
                self.run_menu();
            }
            Hit::PaletteRow(i) => {
                self.overlay_cursor = i;
                self.go_dest();
            }
            Hit::WorkspaceRow(i) => {
                self.close();
                self.set_workspace(i);
            }
            Hit::Key(c) => {
                self.normal_key(c);
            }
            Hit::Close => self.close(),
            Hit::Nothing => {}
        }
    }
}

/// Teclas de apagar. Alguns terminais mandam Ctrl+H no lugar do Backspace. O cursor fica sempre
/// no fim do texto, então Delete apaga como o Backspace.
fn erases(key: &KeyEvent) -> bool {
    match key.code {
        KeyCode::Backspace | KeyCode::Delete => true,
        KeyCode::Char('h' | 'w') => key.modifiers.contains(KeyModifiers::CONTROL),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EB: &str = "exploit/windows/smb/ms17_010_eternalblue";

    fn app() -> App {
        App::new(include_str!("../fixtures/cache_min.json"), None)
    }

    fn keys(a: &mut App, s: &str) {
        for c in s.chars() {
            a.on_key(KeyEvent::from(match c {
                '\n' => KeyCode::Enter,
                '\x1b' => KeyCode::Esc,
                '→' => KeyCode::Right,
                '←' => KeyCode::Left,
                '↓' => KeyCode::Down,
                c => KeyCode::Char(c),
            }));
        }
    }

    fn value(a: &App, name: &str) -> String {
        a.fields().find(|f| f.name == name).unwrap().value.clone()
    }

    fn lhost_of(a: &App) -> usize {
        a.fields().position(|f| f.name == "LHOST").unwrap()
    }

    #[test]
    fn loads_and_lists() {
        let mut a = app();
        assert_eq!(a.modules.len(), 4);
        keys(&mut a, "2");
        assert_eq!(a.visible().len(), 4);
    }

    #[test]
    fn typing_filters_live_and_x_clears() {
        let mut a = app();
        keys(&mut a, "/eternal");
        assert_eq!((a.sec, a.visible().len()), (Sec::Busca, 1));
        keys(&mut a, "\nx");
        assert_eq!(a.visible().len(), 4);
    }

    #[test]
    fn every_erase_key_works_in_the_search() {
        let press = |a: &mut App, c, m| a.on_key(KeyEvent::new(c, m));
        let (none, ctrl, alt) = (KeyModifiers::NONE, KeyModifiers::CONTROL, KeyModifiers::ALT);
        for (code, mods, left) in [
            (KeyCode::Backspace, none, "smb açã"),
            (KeyCode::Delete, none, "smb açã"),
            (KeyCode::Char('h'), ctrl, "smb açã"),
            (KeyCode::Char('w'), ctrl, "smb "),
            (KeyCode::Backspace, ctrl, "smb "),
            (KeyCode::Backspace, alt, "smb "),
            (KeyCode::Char('u'), ctrl, ""),
        ] {
            let mut a = app();
            keys(&mut a, "/smb ação");
            press(&mut a, code, mods);
            assert_eq!(a.query, left, "{code:?} {mods:?}");
        }
        // depois do Enter, apagar reabre a busca; vazia, a tecla não faz nada
        let mut a = app();
        keys(&mut a, "/ab\n");
        assert!(a.edit.is_none());
        press(&mut a, KeyCode::Backspace, none);
        assert_eq!((a.query.as_str(), a.edit), ("a", Some(Edit::Query)));
        keys(&mut a, "\n");
        a.query.clear();
        press(&mut a, KeyCode::Backspace, none);
        assert!(a.edit.is_none());
    }

    #[test]
    fn favorites_show_only_favs() {
        let mut a = app();
        keys(&mut a, "3");
        assert_eq!(a.visible().len(), 0);
        a.favs.push("exploit/unix/ftp/vsftpd_234_backdoor".into());
        assert_eq!(a.visible().len(), 1, "o cache da lista percebe a mudança");
    }

    #[test]
    fn enter_goes_in_and_esc_retraces_the_path() {
        let mut a = app();
        keys(&mut a, "2\n");
        assert_eq!(a.foc, Focus::Detail);
        keys(&mut a, "\n");
        assert_eq!((a.sec, a.foc), (Sec::Usar, Focus::Main));
        keys(&mut a, "m");
        assert_eq!(a.sec, Sec::Hosts);
        keys(&mut a, "\x1b");
        assert_eq!(a.sec, Sec::Usar);
        keys(&mut a, "\x1b");
        assert_eq!((a.sec, a.foc), (Sec::Busca, Focus::Detail));
        keys(&mut a, "\x1b\x1b\x1b");
        assert_eq!((a.sec, a.foc), (Sec::Busca, Focus::Rail));
    }

    #[test]
    fn top_menu_moves_sideways_and_down_enters() {
        let mut a = app();
        a.menu = true;
        a.foc = Focus::Rail;
        a.on_key(KeyEvent::from(KeyCode::Right));
        assert_eq!((a.sec, a.foc), (Sec::Busca, Focus::Rail));
        a.on_key(KeyEvent::from(KeyCode::Left));
        assert_eq!((a.sec, a.foc), (Sec::Inicio, Focus::Rail));
        a.on_key(KeyEvent::from(KeyCode::Down));
        assert_eq!((a.sec, a.foc), (Sec::Inicio, Focus::Main));
    }

    #[test]
    fn filter_panel_cycles_and_keeps_query() {
        let mut a = app();
        keys(&mut a, "2t→");
        assert_eq!(a.filters[0], 1);
        keys(&mut a, "←");
        assert_eq!(a.filters[0], 0);
        a.query = "ssh".into();
        keys(&mut a, "→x\x1b");
        assert_eq!((a.query.as_str(), a.filters), ("ssh", [0; 5]));
        assert!(a.overlay.is_none());
    }

    #[test]
    fn shift_r_launches_the_console() {
        let mut a = app();
        a.use_module(EB);
        keys(&mut a, "R"); // falta RHOSTS: não abre
        assert!(a.launch.is_none());
        a.set_field("RHOSTS", "10.0.0.5");
        a.set_field("LHOST", "10.0.0.1");
        keys(&mut a, "R");
        let cmds = a.launch.take().expect("abriu o console");
        assert_eq!(cmds.first().unwrap(), &format!("use {EB}"));
        assert_eq!(cmds.last().unwrap(), "run");
        assert!(cmds.iter().any(|c| c == "set RHOSTS 10.0.0.5"));
        assert!(cmds.iter().any(|c| c == "set LHOST 10.0.0.1"));
        assert!(!cmds.iter().any(|c| c.starts_with("set PAYLOAD")));
        keys(&mut a, "c"); // check troca o run final
        assert_eq!(a.launch.take().unwrap().last().unwrap(), "check");
    }

    #[test]
    fn shift_r_on_scripts_runs_the_rc() {
        let mut a = app();
        a.use_module(EB);
        a.set_field("RHOSTS", "10.0.0.5");
        a.set_field("LHOST", "10.0.0.1");
        keys(&mut a, "s\n"); // salva o script pelo modal
        keys(&mut a, "6R"); // vai para Scripts e roda
        let cmds = a.launch.take().expect("rodou o script");
        assert_eq!(cmds.first().unwrap(), &format!("use {EB}"));
        assert!(cmds.iter().any(|c| c == "set RHOSTS 10.0.0.5"));
        assert_eq!(cmds.last().unwrap(), "run");
    }

    #[test]
    fn console_tab_opens_a_bare_msfconsole() {
        let mut a = app();
        keys(&mut a, "9\n");
        assert_eq!(a.launch, Some(Vec::new()));
    }

    #[test]
    fn marked_hosts_become_rhosts() {
        let mut a = app();
        a.use_module(EB);
        keys(&mut a, "mn10.0.0.5 srv Windows 10\nn10.0.0.6\na\x1b");
        assert_eq!(a.hosts[0].os, "Windows 10");
        assert_eq!(value(&a, "RHOSTS"), "10.0.0.5 10.0.0.6");
        keys(&mut a, "w");
        keys(&mut a, "nlab web\n");
        assert_eq!(a.workspace(), "lab-web");
        assert!(a.ws_hosts().is_empty() && a.marks.is_empty());
    }

    #[test]
    fn form_is_remembered_and_setg_fills_other_modules() {
        let mut a = app();
        a.use_module(EB);
        let lhost = lhost_of(&a);
        a.sel[Sec::Usar.index()] = lhost;
        keys(&mut a, "\n10.0.0.1\n");
        a.sel[Sec::Usar.index()] = lhost;
        keys(&mut a, "p");
        a.use_module("exploit/unix/ftp/vsftpd_234_backdoor");
        assert_eq!(value(&a, "LHOST"), "10.0.0.1");
        a.set_field("LPORT", "9001");
        a.use_module(EB);
        a.use_module("exploit/unix/ftp/vsftpd_234_backdoor");
        assert_eq!(value(&a, "LPORT"), "9001");
        a.sel[Sec::Usar.index()] = lhost_of(&a);
        keys(&mut a, "p");
        assert!(a.setg.is_empty(), "p de novo desfaz o setg");
    }

    #[test]
    fn run_points_at_the_missing_option() {
        let mut a = app();
        a.use_module(EB);
        a.sel[Sec::Usar.index()] = 1;
        keys(&mut a, "r");
        assert_eq!(a.current_field().unwrap().name, "RHOSTS");
        assert_eq!(a.status(), Some("Falta preencher RHOSTS"));
    }

    #[test]
    fn payload_pick_script_and_copy() {
        let mut a = app();
        a.use_module(EB);
        keys(&mut a, "→↓\n");
        assert_eq!(
            a.current_payload(),
            Some("windows/x64/meterpreter/bind_tcp")
        );
        keys(&mut a, "s\ny"); // s abre o modal, Enter salva com o nome sugerido, y copia
        assert_eq!(a.scripts[0].0, "ms17_010_eternalblue.rc");
        assert!(
            a.scripts[0]
                .1
                .contains("set PAYLOAD windows/x64/meterpreter/bind_tcp")
        );
        assert_eq!(a.clip.as_deref(), Some(a.scripts[0].1.as_str()));
    }

    #[test]
    fn palette_opens_a_module() {
        let mut a = app();
        keys(&mut a, ":vsftpd\n");
        assert_eq!((a.sec, a.foc), (Sec::Busca, Focus::Detail));
        assert!(a.current().unwrap().fullname.contains("vsftpd"));
    }

    #[test]
    fn ctrl_c_quits_while_typing() {
        let mut a = app();
        keys(&mut a, "/");
        a.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(a.should_quit && a.query.is_empty());
    }

    /// Rodapé e menu não podem anunciar tecla que não faz nada.
    #[test]
    fn every_listed_action_has_a_key() {
        for s in 0..9 {
            for foc in [Focus::Rail, Focus::Main, Focus::Detail] {
                let mk = || {
                    let mut a = app();
                    a.use_module(EB);
                    keys(&mut a, "s");
                    a.add_host("10.0.0.5");
                    a.go_section(s);
                    a.foc = foc;
                    a
                };
                if foc == Focus::Detail && !mk().can_detail() {
                    continue;
                }
                for act in mk().actions() {
                    assert!(mk().normal_key(act.code), "{s} {foc:?} {act:?}");
                }
            }
        }
    }

    #[test]
    fn everything_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("msfscope-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let open = || {
            App::new(
                include_str!("../fixtures/cache_min.json"),
                Some(dir.clone()),
            )
        };
        let mut a = open();
        keys(&mut a, "2fnminha nota\n");
        let noted = a.current().unwrap().fullname.clone();
        a.use_module(EB);
        keys(&mut a, "s\nTwnlab\n4n10.0.0.9 alvo Linux\n");
        let b = open();
        assert_eq!(b.note(&noted), Some("minha nota"));
        assert_eq!(b.favs, vec![noted]);
        assert_eq!(b.recents, vec![EB]);
        assert_eq!((b.workspace(), b.theme.pal), ("lab", 1));
        assert_eq!(b.ws_hosts()[0].addr, "10.0.0.9");
        assert_eq!(b.scripts[0].0, "ms17_010_eternalblue.rc");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
