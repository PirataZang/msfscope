//! Terceira coluna: o detalhe do que está escolhido na lista.

use ratatui::layout::Rect;

use super::art;
use super::canvas::{Canvas, Row, scroll_offset, width};
use super::theme::{Ink, rank_ink};
use super::{home, input_at, mtype_help, short, type_ink};
use crate::app::{App, Edit, Focus, Hit, INFO_TABS, Sec, USAR_TABS};
use crate::msf::catalog::Module;
use crate::msf::options::{self, OptRow};
use crate::msf::rank::{rank_help, rank_name};
use crate::util::{clean_multiline, truncate, truncate_left, wrap};

/// Linhas prontas para desenhar, já quebradas na largura.
struct Lines {
    w: usize,
    v: Vec<Row>,
}

impl Lines {
    fn blank(&mut self) {
        self.v.push(Vec::new());
    }
    fn para(&mut self, s: &str, ink: Ink) {
        for l in wrap(&clean_multiline(s), self.w) {
            self.v.push(vec![(l, ink, false)]);
        }
    }
    fn title(&mut self, s: &str) {
        self.blank();
        self.v.push(vec![(s.into(), Ink::Sec, true)]);
    }
    fn kv(&mut self, k: &str, v: &str, ink: Ink) {
        for (n, l) in wrap(v, self.w.saturating_sub(12)).into_iter().enumerate() {
            let k = if n == 0 { k } else { "" };
            self.v
                .push(vec![(format!("{k:<12}"), Ink::Dim, false), (l, ink, false)]);
        }
    }
}

pub fn draw(c: &mut Canvas, app: &mut App, r: Rect) {
    c.hit(r, Hit::Detail);
    match app.sec {
        Sec::Busca | Sec::Favoritos => module(c, app, r),
        Sec::Usar => usar(c, app, r),
        Sec::Scripts => script(c, app, r),
        Sec::Hosts => host(c, app, r),
        _ => {}
    }
}

/// Desenha as linhas a partir da rolagem, que é cortada no fim do texto.
fn flow(c: &mut Canvas, app: &mut App, r: Rect, lines: &[Row]) {
    let h = r.height as usize;
    app.detail_scroll = app.detail_scroll.min(lines.len().saturating_sub(h));
    for (n, l) in lines.iter().skip(app.detail_scroll).take(h).enumerate() {
        c.row(r.x, r.y + n as u16, r.width, l);
    }
    if lines.len() > app.detail_scroll + h {
        c.put(r.right(), r.bottom(), "↓", Ink::Acc, true);
    }
}

/// Faixa de abas com sublinhado. Devolve a área abaixo dela.
fn tabs(c: &mut Canvas, r: Rect, names: &[&str], cur: usize) -> Rect {
    let mut x = r.x;
    for (n, t) in names.iter().enumerate() {
        let w = width(t);
        if x + w > r.right() {
            break;
        }
        let on = n == cur;
        c.put(x, r.y, t, if on { Ink::Acc } else { Ink::Dim }, on);
        let (bar, k) = if on {
            ("━", Ink::Acc)
        } else {
            ("─", Ink::Line)
        };
        c.put(x, r.y + 1, &bar.repeat(w as usize), k, false);
        c.hit(Rect::new(x, r.y, w + 1, 2), Hit::DetailTab(n));
        x += w + 2;
    }
    Rect::new(r.x, r.y + 3, r.width, r.height.saturating_sub(3))
}

/// Ícone do tipo com os dados principais ao lado. Devolve a área abaixo.
fn badge(c: &mut Canvas, m: &Module, r: Rect) -> Rect {
    if r.height < 20 || r.width < 34 {
        return r;
    }
    c.art(r.x, r.y + 1, art::of_type(&m.mtype));
    let (x, w) = (r.x + 19, (r.width - 19) as usize);
    c.pill(x, r.y + 1, &m.mtype, type_ink(&m.mtype));
    c.put(x, r.y + 3, rank_name(m.rank), rank_ink(m.rank), true);
    let mut plat = m.platform.replace(',', " ");
    if let Some(y) = m.year {
        plat = format!("{plat} · {y}");
    }
    let plat = plat.trim_start_matches(" · ");
    c.put(x, r.y + 4, &truncate(plat, w), Ink::Dim, false);
    let extra = match (m.cve_list().first(), m.rport) {
        (Some(v), _) => v.to_string(),
        (None, Some(p)) => format!("porta {p}"),
        _ => String::new(),
    };
    c.put(x, r.y + 5, &truncate(&extra, w), Ink::Hi, false);
    Rect::new(r.x, r.y + 8, r.width, r.height - 8)
}

fn info(l: &mut Lines, m: &Module) {
    for s in wrap(&m.name, l.w) {
        l.v.push(vec![(s, Ink::Fg, true)]);
    }
    l.para(mtype_help(&m.mtype), Ink::Dim);
    l.blank();
    l.kv("Rank", rank_name(m.rank), rank_ink(m.rank));
    l.kv("", rank_help(m.rank), Ink::Dim);
    if m.check {
        let s = "sim, dá para testar se o alvo é vulnerável antes de rodar";
        l.kv("Check", s, Ink::Ok);
    } else {
        l.kv(
            "Check",
            "não há teste prévio; só rodando para saber",
            Ink::Dim,
        );
    }
    if !m.platform.is_empty() {
        l.kv("Plataforma", &m.platform.replace(',', ", "), Ink::Fg);
    }
    let year = m.year.map_or("—".into(), |y| y.to_string());
    l.kv("Disclosure", &year, Ink::Fg);
    if let Some(p) = m.rport {
        l.kv("Porta", &p.to_string(), Ink::Fg);
    }
    let cves = m.cve_list();
    if !cves.is_empty() {
        l.kv("CVE", &cves.join(", "), Ink::Hi);
    }
    l.title("Description (original)");
    l.para(&m.description, Ink::Fg);
}

fn refs(l: &mut Lines, m: &Module) {
    if m.references.is_empty() {
        l.para("Este módulo não cita referências.", Ink::Dim);
    }
    for r in &m.references {
        l.para(r.strip_prefix("URL-").unwrap_or(r), Ink::Fg);
    }
    if !m.authors.is_empty() {
        l.title("Autores");
        l.para(&m.authors.join(" · "), Ink::Dim);
    }
}

fn module(c: &mut Canvas, app: &mut App, r: Rect) {
    let on = app.foc == Focus::Detail;
    let Some(m) = app.current().cloned() else {
        let i = c.pane(r, "Módulo", "", on, "");
        c.put(i.x, i.y + 1, "Nada selecionado.", Ink::Dim, false);
        return;
    };
    let title = truncate_left(
        short(&m.fullname, &m.mtype),
        r.width.saturating_sub(12) as usize,
    );
    let star = if app.is_fav(&m.fullname) { "★" } else { "" };
    let i = c.pane(r, &title, star, on, "");
    let i = badge(c, &m, i);
    let i = tabs(c, i, &INFO_TABS, app.info_tab);
    let mut l = Lines {
        w: i.width as usize,
        v: Vec::new(),
    };
    match app.info_tab {
        0 => info(&mut l, &m),
        1 => {
            let rows = options::build(&m);
            if rows.is_empty() {
                l.para("Sem options próprias.", Ink::Dim);
            }
            for row in &rows {
                match row {
                    OptRow::Group(g) => l.title(g),
                    OptRow::Field(f) => {
                        let v = app
                            .setg
                            .iter()
                            .find(|g| g.0 == f.name)
                            .map_or(&f.value, |g| &g.1);
                        let (v, k) = match (v.is_empty(), f.required) {
                            (false, _) => (v.as_str(), Ink::Hi),
                            (true, true) => ("obrigatório", Ink::Warn),
                            _ => ("opcional", Ink::Dim),
                        };
                        l.kv(&f.name, v, k);
                    }
                }
            }
            l.blank();
            l.para(
                "Conjunto comum de options; a lista exata de cada módulo chega com o motor.",
                Ink::Dim,
            );
        }
        2 => {
            if m.targets.is_empty() {
                l.para("Este módulo não lista targets.", Ink::Dim);
            }
            for (n, t) in m.targets.iter().enumerate() {
                l.v.push(vec![
                    (format!("{n:>2}  "), Ink::Acc, false),
                    (t.clone(), Ink::Fg, false),
                ]);
            }
        }
        3 => refs(&mut l, &m),
        _ if app.edit == Some(Edit::Note) => {
            input_at(c, i.x, i.y, i.width, &app.input, app.edit_cursor, Ink::Fg);
            return;
        }
        _ => match app.note(&m.fullname) {
            Some(n) => l.para(n, Ink::Fg),
            None => l.para("Sem nota. n escreve uma.", Ink::Dim),
        },
    }
    flow(c, app, i, &l.v);
}

fn usar(c: &mut Canvas, app: &mut App, r: Rect) {
    let on = app.foc == Focus::Detail;
    let Some(m) = app.usar_module().cloned() else {
        c.pane(r, "Payload", "", on, "");
        return;
    };
    let i = c.pane(r, USAR_TABS[app.usar_tab], "", on, "");
    let i = badge(c, &m, i);
    let i = tabs(c, i, &USAR_TABS, app.usar_tab);
    let mut l = Lines {
        w: i.width as usize,
        v: Vec::new(),
    };
    match app.usar_tab {
        0 => {
            let items = app.payloads();
            let cur = app
                .current_payload()
                .and_then(|p| items.iter().position(|x| x == p));
            if items.is_empty() {
                l.para("Este módulo não usa payload.", Ink::Dim);
            } else {
                choices(c, app.payload_cursor, on, i, &items, cur);
                let y = i.y + items.len() as u16 + 1;
                let tip = "Escolhas comuns para a plataforma. Para digitar outro, tecle e na linha PAYLOAD.";
                for (n, s) in wrap(tip, i.width as usize).iter().enumerate() {
                    if y + (n as u16) < i.bottom() {
                        c.put(i.x, y + n as u16, s, Ink::Dim, false);
                    }
                }
                return;
            }
        }
        1 => {
            if m.targets.is_empty() {
                l.para(
                    "Este módulo não lista targets: vale o alvo padrão.",
                    Ink::Dim,
                );
            } else {
                choices(c, app.target_cursor, on, i, &m.targets, app.target);
                return;
            }
        }
        2 => {
            for (k, v) in options::advanced(&m) {
                l.v.push(vec![
                    (format!("{k:<16}"), Ink::Dim, false),
                    (v.into(), Ink::Hi, false),
                ]);
            }
            l.blank();
            l.para("Valores comuns, só para leitura nesta fase.", Ink::Dim);
        }
        _ => {
            info(&mut l, &m);
            l.title("Referências");
            refs(&mut l, &m);
        }
    }
    flow(c, app, i, &l.v);
}

/// Lista de escolha única: ◆ marca a aplicada, a barra é o cursor.
fn choices(
    c: &mut Canvas,
    cursor: usize,
    on: bool,
    r: Rect,
    items: &[String],
    applied: Option<usize>,
) {
    let h = r.height as usize;
    let off = scroll_offset(0, cursor, h, items.len());
    for (n, s) in items.iter().enumerate().skip(off).take(h) {
        let l = Rect::new(r.x, r.y + (n - off) as u16, r.width, 1);
        if on && n == cursor {
            c.selected(l, true);
        }
        let is = applied == Some(n);
        let (dot, k) = if is {
            ("◆", Ink::Acc)
        } else {
            ("◇", Ink::Dim)
        };
        c.put(l.x, l.y, dot, k, false);
        let s = truncate_left(s, l.width.saturating_sub(2) as usize);
        c.put(l.x + 2, l.y, &s, if is { Ink::Fg } else { Ink::Dim }, is);
        c.hit(l, Hit::DetailRow(n));
    }
}

fn script(c: &mut Canvas, app: &mut App, r: Rect) {
    let on = app.foc == Focus::Detail;
    let Some((name, text)) = app.scripts.get(app.cursor()).cloned() else {
        c.pane(r, "Script", "", on, "");
        return;
    };
    let i = c.pane(r, &name, "", on, "y copia a linha que roda");
    let mut l = Lines {
        w: i.width as usize,
        v: Vec::new(),
    };
    if let Some(cmd) = app.script_command() {
        l.para(&cmd, Ink::Hi);
        l.blank();
    }
    if text.trim().is_empty() {
        l.para(
            "Vazio. Em Usar, s acrescenta os comandos do módulo.",
            Ink::Dim,
        );
    }
    for (n, line) in text.lines().enumerate() {
        let mut parts = line.splitn(3, ' ');
        let verb = parts.next().unwrap_or("");
        let mut row: Row = Vec::new();
        match verb {
            "use" => {
                if n > 0 {
                    l.blank();
                }
                row.push(("use ".into(), Ink::Acc, true));
                row.push((line[4..].into(), Ink::Fg, true));
            }
            "set" | "setg" => {
                row.push((format!("{verb} "), Ink::Dim, false));
                row.push((format!("{} ", parts.next().unwrap_or("")), Ink::Sec, false));
                row.push((parts.next().unwrap_or("").into(), Ink::Hi, false));
            }
            _ if line.starts_with('#') => row.push((line.into(), Ink::Dim, false)),
            _ => row.push((line.into(), Ink::Ok, false)),
        }
        l.v.push(row);
    }
    flow(c, app, i, &l.v);
}

fn host(c: &mut Canvas, app: &mut App, r: Rect) {
    let on = app.foc == Focus::Detail;
    let Some(h) = app.current_host().cloned() else {
        c.pane(r, "Host", "", on, "");
        return;
    };
    let mut i = c.pane(r, &h.addr, "", on, "m → RHOSTS");
    // com trilho em janela larga, é ele que mostra o desenho
    if (app.menu || c.area().width < 100) && i.height >= 18 {
        c.art(i.x, i.y + 1, home::host_art(&h));
        i = Rect::new(i.x, i.y + 8, i.width, i.height - 8);
    }
    let or_dash = |s: &str| {
        if s.is_empty() {
            "—".to_string()
        } else {
            s.into()
        }
    };
    let mut l = Lines {
        w: i.width as usize,
        v: Vec::new(),
    };
    l.blank();
    l.kv("Nome", &or_dash(&h.name), Ink::Fg);
    l.kv("Sistema", &or_dash(&h.os), Ink::Fg);
    l.kv("Workspace", &h.ws, Ink::Fg);
    if app.marks.contains(&h.addr) {
        l.kv("RHOSTS", "◆ marcado", Ink::Acc);
    } else {
        l.kv("RHOSTS", "não marcado", Ink::Dim);
    }
    l.blank();
    l.para(
        "Marque com m (ou Enter) para somar este alvo ao RHOSTS da tela Usar.",
        Ink::Dim,
    );
    l.para(
        "Com o módulo pronto, Shift+R abre o msfconsole e já roda.",
        Ink::Dim,
    );
    flow(c, app, i, &l.v);
}
