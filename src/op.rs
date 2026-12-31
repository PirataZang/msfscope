//! Tela de Operação: um `msfconsole` vivo embutido num PTY, renderizado dentro da
//! TUI. Diferente do handoff (`launch`), aqui o console roda enquanto a Operação
//! está aberta — então uma sessão em `background` continua viva e visível.
//!
//! `Op` é dono do processo filho, do PTY e do parser de terminal (vt100). Uma
//! thread lê a saída do PTY e alimenta o parser; a `ui` desenha o `screen()` dele.
//!
//! Painel de cima: os comandos do contexto atual. No msf e no meterpreter a lista
//! vem do `help` vivo (completa, agrupada por categoria, com busca); no shell é uma
//! lista curta fixa. Painel de baixo: os campos do comando escolhido. A lógica mora
//! aqui; `ui` só lê.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tui_term::vt100;

/// Qual painel tem o foco do teclado.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Panel {
    Comandos,
    Args,
    Console,
}

/// Contexto atual do console, detectado pelo prompt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ctx {
    Msf,
    Meterpreter,
    Shell,
}

impl Ctx {
    pub fn label(self) -> &'static str {
        match self {
            Ctx::Msf => "msf",
            Ctx::Meterpreter => "meterpreter",
            Ctx::Shell => "shell",
        }
    }
    /// O `help` deste contexto vale a pena carregar ao vivo?
    fn tem_help(self) -> bool {
        matches!(self, Ctx::Msf | Ctx::Meterpreter)
    }
}

/// Tipo de um campo de argumento.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    /// Valor com flag: `-p 4444`. Flag vazia = valor solto na linha.
    Text,
    /// Liga/desliga: só a flag entra na linha quando ligada (`-U`).
    Flag,
    /// Valor posicional, sem flag (`migrate PID`, `set OPÇÃO VALOR`).
    Pos,
}

/// Um campo de argumento de um comando, preenchido como no formulário do Usar.
#[derive(Clone)]
pub struct Arg {
    pub label: &'static str,
    pub flag: &'static str,
    pub kind: ArgKind,
    pub value: String,
}

impl Arg {
    fn text(label: &'static str, flag: &'static str, value: &str) -> Arg {
        Arg { label, flag, kind: ArgKind::Text, value: value.into() }
    }
    fn flag(label: &'static str, flag: &'static str, on: bool) -> Arg {
        Arg { label, flag, kind: ArgKind::Flag, value: if on { "on".into() } else { String::new() } }
    }
    fn pos(label: &'static str, value: &str) -> Arg {
        Arg { label, flag: "", kind: ArgKind::Pos, value: value.into() }
    }
    pub fn ligada(&self) -> bool {
        self.value == "on"
    }
    pub fn alterna(&mut self) {
        self.value = if self.ligada() { String::new() } else { "on".into() };
    }
}

/// Um comando do contexto, com seus campos de argumento e a categoria do `help`.
#[derive(Clone)]
pub struct Cmd {
    pub nome: String,
    pub cmd: String,
    pub dica: String,
    pub cat: String,
    pub args: Vec<Arg>,
}

impl Cmd {
    fn new(cmd: &str, dica: &str, args: Vec<Arg>) -> Cmd {
        Cmd {
            nome: cmd.into(),
            cmd: cmd.into(),
            dica: dica.into(),
            cat: String::new(),
            args,
        }
    }
    /// A linha de comando montada a partir dos campos.
    pub fn linha(&self) -> String {
        let mut p = vec![self.cmd.clone()];
        for a in &self.args {
            match a.kind {
                ArgKind::Flag => {
                    if a.ligada() {
                        p.push(a.flag.to_string());
                    }
                }
                ArgKind::Text => {
                    if !a.value.trim().is_empty() {
                        if !a.flag.is_empty() {
                            p.push(a.flag.to_string());
                        }
                        p.push(a.value.trim().to_string());
                    }
                }
                ArgKind::Pos => {
                    if !a.value.trim().is_empty() {
                        p.push(a.value.trim().to_string());
                    }
                }
            }
        }
        p.join(" ")
    }
}

/// Campos conhecidos de alguns comandos. Os demais recebem um campo livre de args.
fn args_for(nome: &str) -> Vec<Arg> {
    match nome {
        "run" => vec![Arg::pos("script + args", "")],
        "exploit" => vec![Arg::flag("em segundo plano", "-j", true)],
        "set" | "setg" => vec![Arg::pos("opção", ""), Arg::pos("valor", "")],
        "show" => vec![Arg::pos("o quê", "options")],
        "sessions" => vec![
            Arg::flag("listar", "-l", true),
            Arg::text("acessar (N)", "-i", ""),
            Arg::text("encerrar (N)", "-k", ""),
        ],
        "jobs" => vec![Arg::flag("listar", "-l", true), Arg::flag("encerrar todas", "-K", false)],
        "migrate" => vec![Arg::text("por nome", "-N", ""), Arg::pos("por pid", "")],
        "download" => vec![Arg::pos("remoto", ""), Arg::pos("local", "")],
        "upload" => vec![Arg::pos("local", ""), Arg::pos("remoto", "")],
        "cat" | "edit" | "rm" | "cd" | "ls" => vec![Arg::pos("caminho", "")],
        // sem args conhecidos, mas deixa um campo livre opcional
        _ => vec![Arg::text("args", "", "")],
    }
}

/// Lista curta fixa, usada no shell e como ponto de partida enquanto o `help` vivo
/// não chegou. No msf/meterpreter o `help` substitui por completo.
fn cmds_estaticos(ctx: Ctx) -> Vec<Cmd> {
    let nomes: &[(&str, &str)] = match ctx {
        Ctx::Msf => &[
            ("run", "roda o módulo"),
            ("exploit", "roda; -j em segundo plano"),
            ("check", "testa sem rodar"),
            ("set", "define uma opção"),
            ("sessions", "lista e acessa sessões"),
            ("info", "detalhes do módulo"),
            ("back", "sai do módulo"),
        ],
        Ctx::Meterpreter => &[
            ("getuid", "quem a sessão é"),
            ("sysinfo", "dados do alvo"),
            ("shell", "abre um shell do sistema"),
            ("background", "parka a sessão e volta ao msf"),
        ],
        Ctx::Shell => &[
            ("whoami", "usuário atual"),
            ("id", "uid/gid/grupos"),
            ("uname -a", "kernel/arch"),
            ("hostname", "nome da máquina"),
            ("pwd", "diretório atual"),
            ("ls -la", "lista arquivos"),
            ("cat", "mostra um arquivo"),
        ],
    };
    nomes
        .iter()
        .map(|(n, d)| {
            let mut c = Cmd::new(n, d, args_for(n));
            c.cat = "comuns".into();
            c
        })
        .collect()
}

/// Tira sequências ANSI/escape de um texto, pra parsear o `help`.
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // CSI: ESC [ ... <letra>; outras: pula o próximo
            if chars.peek() == Some(&'[') {
                chars.next();
                for d in chars.by_ref() {
                    if d.is_ascii_alphabetic() || d == '~' {
                        break;
                    }
                }
            } else {
                chars.next();
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

/// Parseia a saída do `help` em (categoria, nome, descrição).
fn parse_help(text: &str) -> Vec<(String, String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut cat = String::from("comandos");
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        let next = lines.get(i + 1).map(|s| s.trim()).unwrap_or("");
        // cabeçalho de categoria: linha não indentada seguida de "===="
        if !line.starts_with(' ') && !trimmed.is_empty() && next.len() >= 3 && next.chars().all(|c| c == '=') {
            cat = trimmed.to_string();
            i += 2;
            continue;
        }
        if line.starts_with(' ') && !trimmed.is_empty() {
            // pula cabeçalho da tabela e separador
            let header = trimmed.starts_with("Command") && trimmed.contains("Description");
            let sep = trimmed.chars().all(|c| c == '-' || c == ' ');
            if !header && !sep {
                if let Some(pos) = trimmed.find("  ") {
                    let nome = trimmed[..pos].trim().to_string();
                    let desc = trimmed[pos..].trim().to_string();
                    if !nome.is_empty() && !nome.contains(' ') {
                        out.push((cat.clone(), nome, desc));
                    }
                } else if !trimmed.contains(' ') {
                    out.push((cat.clone(), trimmed.to_string(), String::new()));
                }
            }
        }
        i += 1;
    }
    out
}

/// Edição inline do campo `arg` do comando `cmd` (índice absoluto em `cmds`).
pub struct Editing {
    pub buf: String,
    pub cmd: usize,
    pub arg: usize,
}

/// Sinal que o `Op::key` devolve pro app.
#[derive(PartialEq, Eq)]
pub enum Sig {
    Nada,
    Fechar,
}

const PAGINA: usize = 5;

pub struct Op {
    pub module: String,
    pub target: Option<String>,
    pub payload: Option<String>,

    pub focus: Panel,
    pub ctx: Ctx,
    pub cmds: Vec<Cmd>,
    /// Índices de `cmds` que casam com a busca (ordem de exibição).
    pub view: Vec<usize>,
    /// Seleção dentro de `view`.
    pub sel: usize,
    pub arg_sel: usize,
    pub search: String,
    pub searching: bool,
    pub editing: Option<Editing>,
    pub scroll: usize,

    // carregamento do help vivo
    capture: Arc<Mutex<Vec<u8>>>,
    capturing: Arc<AtomicBool>,
    help_pending: bool,
    help_started: Instant,
    help_ctx: Option<Ctx>,

    // terminal vivo
    parser: Arc<Mutex<vt100::Parser>>,
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    _reader: JoinHandle<()>,
    rows: u16,
    cols: u16,
}

fn io_err(e: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

impl Op {
    /// Sobe um `msfconsole -q` num PTY e já manda os comandos iniciais (use/set/run).
    pub fn start(
        module: String,
        target: Option<String>,
        payload: Option<String>,
        init: &[String],
    ) -> std::io::Result<Op> {
        Op::spawn("msfconsole", &["-q"], module, target, payload, init)
    }

    fn spawn(
        program: &str,
        args: &[&str],
        module: String,
        target: Option<String>,
        payload: Option<String>,
        init: &[String],
    ) -> std::io::Result<Op> {
        let (rows, cols) = (24u16, 80u16);
        let pair = native_pty_system()
            .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
            .map_err(io_err)?;

        let mut cmd = CommandBuilder::new(program);
        for a in args {
            cmd.arg(a);
        }
        cmd.env("TERM", "xterm-256color");
        let child = pair.slave.spawn_command(cmd).map_err(io_err)?;
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().map_err(io_err)?;
        let mut writer = pair.master.take_writer().map_err(io_err)?;
        for line in init {
            let _ = writeln!(writer, "{line}");
        }

        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 5000)));
        let capture = Arc::new(Mutex::new(Vec::new()));
        let capturing = Arc::new(AtomicBool::new(false));
        let p2 = Arc::clone(&parser);
        let cap2 = Arc::clone(&capture);
        let capturing2 = Arc::clone(&capturing);
        let reader_handle = std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if let Ok(mut p) = p2.lock() {
                            p.process(&buf[..n]);
                        }
                        if capturing2.load(Ordering::Relaxed)
                            && let Ok(mut c) = cap2.lock()
                        {
                            c.extend_from_slice(&buf[..n]);
                        }
                    }
                }
            }
        });

        let mut op = Op {
            module,
            target,
            payload,
            focus: Panel::Console,
            ctx: Ctx::Msf,
            cmds: cmds_estaticos(Ctx::Msf),
            view: Vec::new(),
            sel: 0,
            arg_sel: 0,
            search: String::new(),
            searching: false,
            editing: None,
            scroll: 0,
            capture,
            capturing,
            help_pending: false,
            help_started: Instant::now(),
            help_ctx: None,
            parser,
            writer,
            master: pair.master,
            child,
            _reader: reader_handle,
            rows,
            cols,
        };
        op.rebuild_view();
        Ok(op)
    }

    pub fn lock(&self) -> MutexGuard<'_, vt100::Parser> {
        self.parser.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Recalcula a lista visível a partir da busca e trava a seleção no intervalo.
    fn rebuild_view(&mut self) {
        let q = self.search.to_lowercase();
        self.view = self
            .cmds
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                q.is_empty()
                    || c.nome.to_lowercase().contains(&q)
                    || c.dica.to_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect();
        if self.sel >= self.view.len() {
            self.sel = self.view.len().saturating_sub(1);
        }
        self.arg_sel = 0;
    }

    /// Comando selecionado agora (via `view`).
    pub fn atual(&self) -> Option<&Cmd> {
        self.view.get(self.sel).and_then(|&i| self.cmds.get(i))
    }
    pub fn atual_idx(&self) -> Option<usize> {
        self.view.get(self.sel).copied()
    }

    /// Relê o prompt, troca o contexto e pede o `help` novo quando muda.
    pub fn sync_ctx(&mut self) {
        let detected = {
            let g = self.lock();
            detect_ctx(&g.screen().contents())
        };
        if let Some(ctx) = detected
            && ctx != self.ctx
        {
            self.ctx = ctx;
            self.cmds = cmds_estaticos(ctx);
            self.search.clear();
            self.searching = false;
            self.sel = 0;
            self.editing = None;
            self.rebuild_view();
        }
        // pede o help do contexto uma vez
        if self.ctx.tem_help() && self.help_ctx != Some(self.ctx) && !self.help_pending {
            self.request_help();
        }
    }

    fn request_help(&mut self) {
        if let Ok(mut c) = self.capture.lock() {
            c.clear();
        }
        self.capturing.store(true, Ordering::Relaxed);
        self.help_pending = true;
        self.help_started = Instant::now();
        self.send("help");
    }

    /// Chamado a cada quadro: quando a saída do `help` assenta, parseia e popula a
    /// lista de comandos agrupada por categoria.
    pub fn poll_help(&mut self) {
        if !self.help_pending {
            return;
        }
        let texto = {
            let c = self.capture.lock().unwrap_or_else(|e| e.into_inner());
            strip_ansi(&String::from_utf8_lossy(&c))
        };
        let settled = {
            let last = texto.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
            texto.len() > 200
                && (last.contains("meterpreter") || last.contains("msf"))
                && last.trim_end().ends_with('>')
        };
        let timeout = self.help_started.elapsed() > Duration::from_secs(5);
        if !settled && !timeout {
            return;
        }
        self.help_pending = false;
        self.capturing.store(false, Ordering::Relaxed);

        let parsed = parse_help(&texto);
        if parsed.len() >= 4 {
            self.cmds = parsed
                .into_iter()
                .map(|(cat, nome, desc)| Cmd {
                    args: args_for(&nome),
                    nome: nome.clone(),
                    cmd: nome,
                    dica: desc,
                    cat,
                })
                .collect();
            self.sel = 0;
            self.rebuild_view();
        }
        self.help_ctx = Some(self.ctx);
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        let rows = rows.max(1);
        let cols = cols.max(1);
        if (rows, cols) == (self.rows, self.cols) {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        self.lock().screen_mut().set_size(rows, cols);
        let _ = self.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
    }

    /// Aplica a rolagem do console no screen antes de desenhar e sincroniza o valor.
    pub fn aplicar_scroll(&mut self) {
        let want = self.scroll;
        let actual = {
            let mut g = self.lock();
            g.screen_mut().set_scrollback(want);
            g.screen().scrollback()
        };
        self.scroll = actual;
    }

    pub fn finished(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    pub fn send(&mut self, line: &str) {
        let _ = writeln!(self.writer, "{line}");
    }

    pub fn send_key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let bytes: Vec<u8> = match k.code {
            KeyCode::Char(c) if ctrl && c.is_ascii_alphabetic() => {
                vec![(c.to_ascii_uppercase() as u8) & 0x1f]
            }
            KeyCode::Char(c) => c.to_string().into_bytes(),
            KeyCode::Enter => b"\r".to_vec(),
            KeyCode::Backspace => b"\x7f".to_vec(),
            KeyCode::Up => b"\x1b[A".to_vec(),
            KeyCode::Down => b"\x1b[B".to_vec(),
            KeyCode::Right => b"\x1b[C".to_vec(),
            KeyCode::Left => b"\x1b[D".to_vec(),
            KeyCode::Home => b"\x1b[H".to_vec(),
            KeyCode::End => b"\x1b[F".to_vec(),
            KeyCode::Delete => b"\x1b[3~".to_vec(),
            _ => return,
        };
        self.scroll = 0; // digitar volta pro fim do histórico
        let _ = self.writer.write_all(&bytes);
    }

    pub fn cycle_focus(&mut self) {
        self.focus = match self.focus {
            Panel::Comandos => Panel::Args,
            Panel::Args => Panel::Console,
            Panel::Console => Panel::Comandos,
        };
    }

    pub fn key(&mut self, k: KeyEvent) -> Sig {
        // Ctrl+D encerra de qualquer foco, inclusive de dentro do console.
        if k.code == KeyCode::Char('d') && k.modifiers.contains(KeyModifiers::CONTROL) {
            return Sig::Fechar;
        }
        if self.searching {
            return self.key_search(k);
        }
        if self.editing.is_some() {
            return self.key_editing(k);
        }
        if k.code == KeyCode::Tab {
            self.cycle_focus();
            return Sig::Nada;
        }
        match self.focus {
            Panel::Console => {
                match k.code {
                    KeyCode::Esc => self.focus = Panel::Comandos,
                    KeyCode::PageUp => self.scroll = self.scroll.saturating_add(PAGINA),
                    KeyCode::PageDown => self.scroll = self.scroll.saturating_sub(PAGINA),
                    _ => self.send_key(k),
                }
                Sig::Nada
            }
            Panel::Comandos => self.key_comandos(k),
            Panel::Args => self.key_args(k),
        }
    }

    fn key_search(&mut self, k: KeyEvent) -> Sig {
        match k.code {
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.search.push(c);
                self.rebuild_view();
            }
            KeyCode::Backspace => {
                self.search.pop();
                self.rebuild_view();
            }
            KeyCode::Enter => self.searching = false,
            KeyCode::Esc => {
                self.search.clear();
                self.searching = false;
                self.rebuild_view();
            }
            _ => {}
        }
        Sig::Nada
    }

    fn key_editing(&mut self, k: KeyEvent) -> Sig {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let Some(ed) = self.editing.as_mut() else {
            return Sig::Nada;
        };
        match k.code {
            KeyCode::Char(c) if !ctrl => ed.buf.push(c),
            KeyCode::Backspace => {
                ed.buf.pop();
            }
            KeyCode::Esc => self.editing = None,
            KeyCode::Enter => {
                let ed = self.editing.take().unwrap();
                if let Some(a) = self.cmds.get_mut(ed.cmd).and_then(|c| c.args.get_mut(ed.arg)) {
                    a.value = ed.buf;
                }
            }
            _ => {}
        }
        Sig::Nada
    }

    fn mover_cmd(&mut self, d: isize) {
        let n = self.view.len();
        if n == 0 {
            return;
        }
        self.sel = self.sel.saturating_add_signed(d).min(n - 1);
        self.arg_sel = 0;
    }

    fn mover_arg(&mut self, d: isize) {
        let n = self.atual().map(|c| c.args.len()).unwrap_or(0);
        if n == 0 {
            return;
        }
        self.arg_sel = self.arg_sel.saturating_add_signed(d).min(n - 1);
    }

    fn ativar_campo(&mut self) {
        let Some(ci) = self.atual_idx() else { return };
        let arg = self.arg_sel;
        let Some(a) = self.cmds.get_mut(ci).and_then(|c| c.args.get_mut(arg)) else {
            return;
        };
        if a.kind == ArgKind::Flag {
            a.alterna();
        } else {
            self.editing = Some(Editing { buf: a.value.clone(), cmd: ci, arg });
        }
    }

    fn enviar(&mut self) {
        if let Some(c) = self.atual() {
            let linha = c.linha();
            self.send(&linha);
            self.focus = Panel::Console;
            self.scroll = 0;
        }
    }

    fn key_comandos(&mut self, k: KeyEvent) -> Sig {
        match k.code {
            KeyCode::Up | KeyCode::Char('k') => self.mover_cmd(-1),
            KeyCode::Down | KeyCode::Char('j') => self.mover_cmd(1),
            KeyCode::Char('/') => self.searching = true,
            KeyCode::Enter => self.focus = Panel::Args,
            KeyCode::Char('R') => self.enviar(),
            KeyCode::Esc => {
                if self.search.is_empty() {
                    return Sig::Fechar;
                }
                self.search.clear();
                self.rebuild_view();
            }
            _ => {}
        }
        Sig::Nada
    }

    fn key_args(&mut self, k: KeyEvent) -> Sig {
        match k.code {
            KeyCode::Up | KeyCode::Char('k') => self.mover_arg(-1),
            KeyCode::Down | KeyCode::Char('j') => self.mover_arg(1),
            KeyCode::Char('e') | KeyCode::Enter | KeyCode::Char(' ') => self.ativar_campo(),
            KeyCode::Char('R') => self.enviar(),
            KeyCode::Esc => return Sig::Fechar,
            _ => {}
        }
        Sig::Nada
    }
}

/// Classifica o contexto pela última linha não vazia da tela (o prompt). `None`
/// quando não dá pra ter certeza: aí o chamador mantém o contexto anterior.
fn detect_ctx(contents: &str) -> Option<Ctx> {
    let last = contents
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim_end();
    if last.contains("meterpreter") {
        Some(Ctx::Meterpreter)
    } else if last.contains("msf") {
        Some(Ctx::Msf)
    } else if last.ends_with('$') || last.ends_with('#') {
        Some(Ctx::Shell)
    } else {
        None
    }
}

impl Drop for Op {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

#[cfg(test)]
pub(crate) fn test_op() -> Op {
    Op::spawn(
        "cat",
        &[],
        "exploit/windows/smb/ms17_010_eternalblue".into(),
        Some("10.0.0.5".into()),
        Some("windows/x64/meterpreter/reverse_tcp".into()),
        &[],
    )
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operacao_renders_at_80x24_and_120x40() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;
        for (w, h) in [(80u16, 24u16), (120u16, 40u16)] {
            let mut app = crate::app::App::default();
            app.op = Some(test_op());
            if let Some(op) = app.op.as_mut() {
                op.focus = Panel::Args;
                op.sel = op.view.iter().position(|&i| op.cmds[i].nome == "sessions").unwrap_or(0);
            }
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        }
    }

    #[test]
    fn command_assembles_line_from_fields() {
        let c = Cmd::new("migrate", "", vec![Arg::text("por nome", "-N", "explorer.exe")]);
        assert_eq!(c.linha(), "migrate -N explorer.exe");
        let c = Cmd::new("sessions", "", vec![Arg::flag("listar", "-l", false), Arg::text("acessar", "-i", "2")]);
        assert_eq!(c.linha(), "sessions -i 2");
        let c = Cmd::new("run", "", vec![]);
        assert_eq!(c.linha(), "run");
    }

    #[test]
    fn help_is_parsed_into_categories() {
        let help = "\
Core Commands
=============

    Command       Description
    -------       -----------
    background    Backgrounds the current session
    sessions      Quickly switch to another session

Stdapi: System Commands
=======================

    Command       Description
    -------       -----------
    getuid        Get the user that the server is running as
    ps            List running processes
";
        let p = parse_help(help);
        assert!(p.iter().any(|(cat, n, _)| cat == "Core Commands" && n == "background"));
        assert!(p.iter().any(|(cat, n, _)| cat == "Stdapi: System Commands" && n == "getuid"));
        assert_eq!(p.len(), 4);
    }

    #[test]
    fn search_filters_commands() {
        let mut op = test_op();
        op.cmds = vec![
            Cmd::new("getuid", "quem", vec![]),
            Cmd::new("sysinfo", "dados", vec![]),
            Cmd::new("getpid", "processo", vec![]),
        ];
        op.search = "get".into();
        op.rebuild_view();
        assert_eq!(op.view.len(), 2);
    }

    #[test]
    fn ctx_detected_from_prompt() {
        assert_eq!(detect_ctx("meterpreter > "), Some(Ctx::Meterpreter));
        assert_eq!(detect_ctx("msf6 exploit(x) > "), Some(Ctx::Msf));
        assert_eq!(detect_ctx("www-data@host:/tmp$"), Some(Ctx::Shell));
        assert_eq!(detect_ctx("[*] carregando banner"), None);
    }

    #[test]
    fn strip_ansi_removes_escapes() {
        assert_eq!(strip_ansi("\x1b[32mverde\x1b[0m"), "verde");
        assert_eq!(strip_ansi("a\rb"), "ab");
    }

    #[test]
    fn pty_output_reaches_the_parser() {
        let pair = native_pty_system()
            .openpty(PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 })
            .unwrap();
        let mut cmd = CommandBuilder::new("printf");
        cmd.arg("ola-mundo");
        let mut child = pair.slave.spawn_command(cmd).unwrap();
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().unwrap();
        let parser = Arc::new(Mutex::new(vt100::Parser::new(24, 80, 0)));
        let p2 = Arc::clone(&parser);
        let h = std::thread::spawn(move || {
            let mut buf = [0u8; 1024];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                p2.lock().unwrap().process(&buf[..n]);
            }
        });
        let _ = child.wait();
        h.join().unwrap();
        let p = parser.lock().unwrap();
        assert!(p.screen().contents().contains("ola-mundo"));
    }
}
