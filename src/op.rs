//! Tela de Operação: um `msfconsole` vivo embutido num PTY, renderizado dentro da
//! TUI. Diferente do handoff (`launch`), aqui o console roda enquanto a Operação
//! está aberta — então uma sessão em `background` continua viva e visível.
//!
//! `Op` é dono do processo filho, do PTY e do parser de terminal (vt100). Uma
//! thread lê a saída do PTY e alimenta o parser; a `ui` desenha o `screen()` dele.
//!
//! Painel de cima: os comandos disponíveis no contexto atual (o que o `help`
//! mostraria), que muda conforme você está no prompt do msf, num meterpreter ou
//! num shell. Painel de baixo: os args do comando escolhido, que você preenche e
//! manda pro console. A lógica mora aqui; `ui` só lê.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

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

/// Um comando do contexto, com seus campos de argumento. A linha enviada é `cmd`
/// montado a partir dos campos preenchidos.
#[derive(Clone)]
pub struct Cmd {
    pub nome: &'static str,
    pub cmd: &'static str,
    pub dica: &'static str,
    pub args: Vec<Arg>,
}

impl Cmd {
    fn new(cmd: &'static str, dica: &'static str, args: Vec<Arg>) -> Cmd {
        Cmd { nome: cmd, cmd, dica, args }
    }
    /// A linha de comando montada a partir dos campos.
    pub fn linha(&self) -> String {
        let mut p = vec![self.cmd.to_string()];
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

/// Comandos comuns por contexto. Espelha o `help`; estático por enquanto, dá pra
/// puxar do `help` vivo depois. ponytail: tabela fixa agora, parsing quando precisar.
fn cmds_for(ctx: Ctx) -> Vec<Cmd> {
    match ctx {
        Ctx::Msf => vec![
            Cmd::new("run", "roda o módulo", vec![]),
            Cmd::new("exploit", "roda; -j em segundo plano", vec![Arg::flag("em segundo plano", "-j", true)]),
            Cmd::new("check", "testa sem rodar", vec![]),
            Cmd::new("set", "define uma opção", vec![Arg::pos("opção", ""), Arg::pos("valor", "")]),
            Cmd::new("show", "options · payloads · targets", vec![Arg::pos("o quê", "options")]),
            Cmd::new("sessions", "lista e acessa sessões", vec![
                Arg::flag("listar", "-l", true),
                Arg::text("acessar (N)", "-i", ""),
                Arg::text("encerrar (N)", "-k", ""),
            ]),
            Cmd::new("jobs", "tarefas em segundo plano", vec![
                Arg::flag("listar", "-l", true),
                Arg::flag("encerrar todas", "-K", false),
            ]),
            Cmd::new("info", "detalhes do módulo", vec![]),
            Cmd::new("back", "sai do módulo", vec![]),
        ],
        Ctx::Meterpreter => vec![
            Cmd::new("getuid", "quem a sessão é", vec![]),
            Cmd::new("sysinfo", "dados do alvo", vec![]),
            Cmd::new("getpid", "processo atual", vec![]),
            Cmd::new("ps", "lista processos", vec![]),
            Cmd::new("migrate", "move pra outro processo", vec![
                Arg::text("por nome", "-N", ""),
                Arg::pos("por pid", ""),
            ]),
            Cmd::new("screenshot", "captura a tela", vec![]),
            Cmd::new("shell", "abre um shell do sistema", vec![]),
            Cmd::new("download", "baixa um arquivo", vec![
                Arg::pos("remoto", ""),
                Arg::pos("local", ""),
            ]),
            Cmd::new("upload", "envia um arquivo", vec![
                Arg::pos("local", ""),
                Arg::pos("remoto", ""),
            ]),
            Cmd::new("background", "parka a sessão e volta ao msf", vec![]),
        ],
        Ctx::Shell => vec![
            Cmd::new("whoami", "usuário atual", vec![]),
            Cmd::new("id", "uid/gid/grupos", vec![]),
            Cmd::new("uname", "kernel/arch", vec![Arg::flag("tudo", "-a", true)]),
            Cmd::new("hostname", "nome da máquina", vec![]),
            Cmd::new("pwd", "diretório atual", vec![]),
            Cmd::new("ls", "lista arquivos", vec![
                Arg::flag("detalhado", "-la", true),
                Arg::pos("caminho", ""),
            ]),
            Cmd::new("cat", "mostra um arquivo", vec![Arg::pos("arquivo", "")]),
        ],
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

/// Edição inline do campo `arg` do comando `cmd`.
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

pub struct Op {
    // contexto, só pra mostrar no cabeçalho
    pub module: String,
    pub target: Option<String>,
    pub payload: Option<String>,

    // estado da interface
    pub focus: Panel,
    pub ctx: Ctx,
    pub cmds: Vec<Cmd>,
    pub cmd_sel: usize,
    pub arg_sel: usize,
    pub editing: Option<Editing>,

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
    /// Sobe um `msfconsole -q` num PTY e já manda os comandos iniciais (use/set).
    /// Não roda o exploit sozinho: isso fica pra ação `run`.
    pub fn start(
        module: String,
        target: Option<String>,
        payload: Option<String>,
        init: &[String],
    ) -> std::io::Result<Op> {
        Op::spawn("msfconsole", &["-q"], module, target, payload, init)
    }

    /// Igual ao `start`, mas com o programa explícito (os testes sobem um processo
    /// barato no lugar do msfconsole).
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
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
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

        // comandos iniciais ficam na fila do PTY até o msfconsole terminar de subir
        for line in init {
            let _ = writeln!(writer, "{line}");
        }

        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 5000)));
        let p2 = Arc::clone(&parser);
        let reader_handle = std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if let Ok(mut p) = p2.lock() {
                            p.process(&buf[..n]);
                        }
                    }
                }
            }
        });

        Ok(Op {
            module,
            target,
            payload,
            focus: Panel::Console,
            ctx: Ctx::Msf,
            cmds: cmds_for(Ctx::Msf),
            cmd_sel: 0,
            arg_sel: 0,
            editing: None,
            parser,
            writer,
            master: pair.master,
            child,
            _reader: reader_handle,
            rows,
            cols,
        })
    }

    /// Trava o parser para a `ui` ler o `screen()`.
    pub fn lock(&self) -> MutexGuard<'_, vt100::Parser> {
        self.parser.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Relê o prompt e troca a lista de comandos quando o contexto muda (msf →
    /// meterpreter → shell). Mantém o contexto quando o prompt está ambíguo.
    pub fn sync_ctx(&mut self) {
        let detected = {
            let g = self.lock();
            detect_ctx(&g.screen().contents())
        };
        if let Some(ctx) = detected
            && ctx != self.ctx
        {
            self.ctx = ctx;
            self.cmds = cmds_for(ctx);
            self.cmd_sel = 0;
            self.arg_sel = 0;
            self.editing = None;
        }
    }

    /// Comando selecionado agora.
    pub fn atual(&self) -> Option<&Cmd> {
        self.cmds.get(self.cmd_sel)
    }

    /// Ajusta o tamanho do terminal embutido quando a área de desenho muda.
    pub fn resize(&mut self, rows: u16, cols: u16) {
        let rows = rows.max(1);
        let cols = cols.max(1);
        if (rows, cols) == (self.rows, self.cols) {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        self.lock().screen_mut().set_size(rows, cols);
        let _ = self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        });
    }

    /// O processo do msfconsole já terminou (usuário deu `exit`, ou morreu)?
    pub fn finished(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    /// Escreve uma linha no console e roda (Enter).
    pub fn send(&mut self, line: &str) {
        let _ = writeln!(self.writer, "{line}");
    }

    /// Encaminha uma tecla crua pro console (só quando o console está focado).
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
        let _ = self.writer.write_all(&bytes);
    }

    /// Alterna o foco: Comandos → Args → Console → Comandos.
    pub fn cycle_focus(&mut self) {
        self.focus = match self.focus {
            Panel::Comandos => Panel::Args,
            Panel::Args => Panel::Console,
            Panel::Console => Panel::Comandos,
        };
    }

    /// Trata uma tecla na Operação. Devolve `Sig::Fechar` quando é pra sair.
    pub fn key(&mut self, k: KeyEvent) -> Sig {
        // Ctrl+D encerra de qualquer foco, inclusive de dentro do console.
        if k.code == KeyCode::Char('d') && k.modifiers.contains(KeyModifiers::CONTROL) {
            return Sig::Fechar;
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
                if k.code == KeyCode::Esc {
                    self.focus = Panel::Comandos; // Esc sai do console pro painel
                } else {
                    self.send_key(k);
                }
                Sig::Nada
            }
            Panel::Comandos => self.key_comandos(k),
            Panel::Args => self.key_args(k),
        }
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

    /// Move a seleção de comando (painel de cima) e zera o campo selecionado.
    fn mover_cmd(&mut self, d: isize) {
        let n = self.cmds.len();
        if n == 0 {
            return;
        }
        self.cmd_sel = self.cmd_sel.saturating_add_signed(d).min(n - 1);
        self.arg_sel = 0;
    }

    /// Move a seleção de campo dentro do comando atual (painel de baixo).
    fn mover_arg(&mut self, d: isize) {
        let n = self.atual().map(|c| c.args.len()).unwrap_or(0);
        if n == 0 {
            return;
        }
        self.arg_sel = self.arg_sel.saturating_add_signed(d).min(n - 1);
    }

    /// Enter/`e` num campo: liga/desliga uma flag, ou começa a editar o texto.
    fn ativar_campo(&mut self) {
        let (cmd, arg) = (self.cmd_sel, self.arg_sel);
        let Some(a) = self.cmds.get_mut(cmd).and_then(|c| c.args.get_mut(arg)) else {
            return;
        };
        if a.kind == ArgKind::Flag {
            a.alterna();
        } else {
            self.editing = Some(Editing {
                buf: a.value.clone(),
                cmd,
                arg,
            });
        }
    }

    /// Manda a linha montada do comando selecionado pro console.
    fn enviar(&mut self) {
        if let Some(c) = self.atual() {
            let linha = c.linha();
            self.send(&linha);
            self.focus = Panel::Console;
        }
    }

    fn key_comandos(&mut self, k: KeyEvent) -> Sig {
        match k.code {
            KeyCode::Up | KeyCode::Char('k') => self.mover_cmd(-1),
            KeyCode::Down | KeyCode::Char('j') => self.mover_cmd(1),
            KeyCode::Enter => self.focus = Panel::Args, // vai pros campos do comando
            KeyCode::Char('R') => self.enviar(),
            KeyCode::Esc => return Sig::Fechar,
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

impl Drop for Op {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

#[cfg(test)]
pub(crate) fn test_op() -> Op {
    // `cat` sem args lê stdin pra sempre: fica vivo, serve de console falso.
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
                op.ctx = Ctx::Msf;
                op.cmds = cmds_for(Ctx::Msf);
                op.focus = Panel::Args;
                op.cmd_sel = 5; // sessions: exercita campos (flag + texto)
            }
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        }
    }

    #[test]
    fn command_assembles_line_from_fields() {
        let c = Cmd::new(
            "migrate",
            "",
            vec![Arg::text("por nome", "-N", "explorer.exe"), Arg::pos("por pid", "")],
        );
        assert_eq!(c.linha(), "migrate -N explorer.exe");

        let c = Cmd::new(
            "sessions",
            "",
            vec![
                Arg::flag("listar", "-l", false),
                Arg::text("acessar", "-i", "2"),
            ],
        );
        assert_eq!(c.linha(), "sessions -i 2");

        let c = Cmd::new("run", "", vec![]);
        assert_eq!(c.linha(), "run");
    }

    #[test]
    fn ctx_detected_from_prompt() {
        assert_eq!(detect_ctx("meterpreter > "), Some(Ctx::Meterpreter));
        assert_eq!(detect_ctx("msf6 exploit(x) > "), Some(Ctx::Msf));
        assert_eq!(detect_ctx("www-data@host:/tmp$"), Some(Ctx::Shell));
        assert_eq!(detect_ctx("[*] carregando banner"), None);
    }

    // Plumbing do PTY: sobe um processo barato, confirma que a saída chega ao parser.
    #[test]
    fn pty_output_reaches_the_parser() {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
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
        let line0 = p.screen().contents();
        assert!(line0.contains("ola-mundo"), "tela: {line0:?}");
    }
}
