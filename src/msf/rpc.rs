//! Cliente MessagePack-RPC do Metasploit (msfrpcd), síncrono e sem SSL.
//!
//! O msfrpcd segura UMA instância do framework. Falar com ela por RPC é o único
//! jeito de listar e acessar sessões vivas que não estão no console que você abriu.
//! Transporte: POST msgpack em `http://127.0.0.1:55553/api/` (daemon com `-S`).
//! Protocolo: body é um array `[metodo, token, args...]`; em `auth.login` não vai token.

use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use rmpv::Value;

const HOST: &str = "127.0.0.1";
const PORT: u16 = 55553;
const USER: &str = "msf";
// ponytail: RPC síncrono no loop principal; mover pra thread se a UI engasgar.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
// O framework demora a subir no primeiro start; teto generoso pro poll da porta.
const BOOT_TIMEOUT: Duration = Duration::from_secs(45);

pub struct Client {
    addr: String,
    token: String,
}

#[derive(Clone, Debug, Default)]
pub struct SessionRow {
    pub id: String,
    pub kind: String,
    pub peer: String,
    pub info: String,
}

#[derive(Clone, Debug, Default)]
pub struct JobRow {
    pub id: String,
    pub name: String,
}

impl Client {
    /// Conecta num msfrpcd que já esteja no ar; se não houver, sobe um e espera.
    /// O daemon sobrevive ao msfscope de propósito: as sessões vivem nele.
    pub fn connect_or_start() -> io::Result<Client> {
        let (user, pass) = load_or_make_creds()?;
        let addr = format!("{HOST}:{PORT}");

        // 1) daemon já de pé? tenta logar direto.
        if port_open(&addr) {
            if let Ok(c) = login(&addr, &user, &pass) {
                return Ok(c);
            }
            // Porta aberta mas a senha não bate: é outro daemon, não dá pra assumir.
            return Err(io::Error::other(format!(
                "há algo escutando em {addr} que recusou o login; \
                 feche esse daemon ou apague ~/.msf4/msfscope-rpcd.json"
            )));
        }

        // 2) sobe o daemon (ele mesmo vai pra background) e espera a porta.
        start_daemon(&pass)?;
        let deadline = Instant::now() + BOOT_TIMEOUT;
        while Instant::now() < deadline {
            if port_open(&addr)
                && let Ok(c) = login(&addr, &user, &pass)
            {
                return Ok(c);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        Err(io::Error::other(
            "o msfrpcd não subiu a tempo (veja se `msfrpcd` está no PATH)",
        ))
    }

    /// Faz uma chamada RPC. Insere o token depois do método (exceto nas noauth).
    pub fn call(&self, method: &str, args: Vec<Value>) -> io::Result<Value> {
        let mut msg = Vec::with_capacity(args.len() + 2);
        msg.push(Value::from(method));
        msg.push(Value::from(self.token.as_str()));
        msg.extend(args);
        let reply = post(&self.addr, &Value::Array(msg))?;
        check_error(reply)
    }

    pub fn sessions(&self) -> io::Result<Vec<SessionRow>> {
        let v = self.call("session.list", vec![])?;
        Ok(map_entries(&v)
            .into_iter()
            .map(|(id, info)| SessionRow {
                id,
                kind: get_str(&info, "type"),
                peer: get_str(&info, "tunnel_peer"),
                info: get_str(&info, "info"),
            })
            .collect())
    }

    pub fn jobs(&self) -> io::Result<Vec<JobRow>> {
        let v = self.call("job.list", vec![])?;
        Ok(map_entries(&v)
            .into_iter()
            .map(|(id, name)| JobRow {
                id,
                name: val_str(&name).unwrap_or("").to_string(),
            })
            .collect())
    }

    pub fn job_stop(&self, id: &str) -> io::Result<()> {
        self.call("job.stop", vec![Value::from(id)])?;
        Ok(())
    }

    pub fn session_stop(&self, id: &str) -> io::Result<()> {
        // session.stop quer o id como inteiro.
        let n: i64 = id.parse().unwrap_or(0);
        self.call("session.stop", vec![Value::from(n)])?;
        Ok(())
    }

    pub fn console_create(&self) -> io::Result<String> {
        let v = self.call("console.create", vec![])?;
        Ok(get_str(&v, "id"))
    }

    pub fn console_write(&self, id: &str, data: &str) -> io::Result<()> {
        self.call("console.write", vec![Value::from(id), Value::from(data)])?;
        Ok(())
    }

    /// Lê a saída pendente do console: `(dados, prompt, ocupado)`.
    pub fn console_read(&self, id: &str) -> io::Result<(String, String, bool)> {
        let v = self.call("console.read", vec![Value::from(id)])?;
        Ok((
            get_str(&v, "data"),
            get_str(&v, "prompt"),
            get_bool(&v, "busy"),
        ))
    }

    pub fn console_destroy(&self, id: &str) -> io::Result<()> {
        self.call("console.destroy", vec![Value::from(id)])?;
        Ok(())
    }
}

fn login(addr: &str, user: &str, pass: &str) -> io::Result<Client> {
    // auth.login é noauth: array sem token.
    let msg = Value::Array(vec![
        Value::from("auth.login"),
        Value::from(user),
        Value::from(pass),
    ]);
    let reply = check_error(post(addr, &msg)?)?;
    match get_str(&reply, "token") {
        t if !t.is_empty() => Ok(Client {
            addr: addr.to_string(),
            token: t,
        }),
        _ => Err(io::Error::other("auth.login não devolveu token")),
    }
}

/// POST msgpack e devolve o Value da resposta. `Connection: close` deixa ler até o EOF.
fn post(addr: &str, body: &Value) -> io::Result<Value> {
    let mut buf = Vec::new();
    rmpv::encode::write_value(&mut buf, body)
        .map_err(|e| io::Error::other(format!("msgpack: {e}")))?;

    let sock = addr
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::other("endereço inválido"))?;
    let mut stream = TcpStream::connect_timeout(&sock, CALL_TIMEOUT)?;
    stream.set_read_timeout(Some(CALL_TIMEOUT))?;
    stream.set_write_timeout(Some(CALL_TIMEOUT))?;

    let req = format!(
        "POST /api/ HTTP/1.1\r\nHost: {addr}\r\nContent-Type: binary/message-pack\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        buf.len()
    );
    stream.write_all(req.as_bytes())?;
    stream.write_all(&buf)?;
    stream.flush()?;

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw)?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| io::Error::other("resposta HTTP sem corpo"))?;
    let body = &raw[split + 4..];
    rmpv::decode::read_value(&mut &body[..])
        .map_err(|e| io::Error::other(format!("msgpack inválido: {e}")))
}

/// O msf devolve `{error: true, error_message: ...}` em falha; vira `Err`.
fn check_error(v: Value) -> io::Result<Value> {
    if get_bool(&v, "error") {
        let msg = get_str(&v, "error_message");
        let msg = if msg.is_empty() {
            get_str(&v, "error_string")
        } else {
            msg
        };
        return Err(io::Error::other(format!("RPC: {msg}")));
    }
    Ok(v)
}

fn start_daemon(pass: &str) -> io::Result<()> {
    Command::new("msfrpcd")
        .args([
            "-a", HOST, "-p", "55553", "-S", "-U", USER, "-P", pass,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| io::Error::other(format!("não consegui rodar msfrpcd: {e}")))?
        // O msfrpcd já se joga pra background (fork): o processo que demos spawn sai rápido.
        .wait()
        .map(|_| ())
}

fn port_open(addr: &str) -> bool {
    addr.to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next())
        .map(|a| TcpStream::connect_timeout(&a, Duration::from_millis(300)).is_ok())
        .unwrap_or(false)
}

fn creds_path() -> Option<PathBuf> {
    crate::util::user_home().map(|h| h.join(".msf4").join("msfscope-rpcd.json"))
}

/// Lê user/senha persistidos; se não houver, gera senha e grava (0600).
fn load_or_make_creds() -> io::Result<(String, String)> {
    let path = creds_path().ok_or_else(|| io::Error::other("sem HOME pra guardar creds"))?;
    if let Ok(txt) = std::fs::read_to_string(&path)
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt)
        && let Some(p) = v.get("pass").and_then(|p| p.as_str())
    {
        let u = v.get("user").and_then(|u| u.as_str()).unwrap_or(USER);
        return Ok((u.to_string(), p.to_string()));
    }
    let pass = random_pass();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let json = format!(
        "{{\"host\":\"{HOST}\",\"port\":{PORT},\"user\":\"{USER}\",\"pass\":\"{pass}\"}}\n"
    );
    std::fs::write(&path, json)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok((USER.to_string(), pass))
}

fn random_pass() -> String {
    // 18 bytes de /dev/urandom em base64; sem dep de random.
    // ATENÇÃO: /dev/urandom é infinito — ler só os 18 bytes com read_exact,
    // nunca `fs::read` (que leria sem fim e estouraria a memória).
    let mut buf = [0u8; 18];
    let bytes = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf).map(|()| buf))
        .unwrap_or_else(|_| {
            // fallback: tempo atual, bom o bastante pra um daemon local efêmero.
            let n = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let mut b = [0u8; 18];
            let t = n.to_le_bytes();
            for (i, slot) in b.iter_mut().enumerate() {
                *slot = t[i % t.len()];
            }
            b
        });
    crate::util::base64(&bytes).replace(['+', '/', '='], "A")
}

// ---- helpers de rmpv::Value ----

/// Texto de um Value. O msf manda strings como msgpack `bin` (Ruby trata String
/// como binário), então aceitamos tanto String quanto Binary.
fn val_str(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => s.as_str(),
        Value::Binary(b) => std::str::from_utf8(b).ok(),
        _ => None,
    }
}

/// Pega `key` de um Value-mapa como String ("" se faltar ou não for texto).
fn get_str(v: &Value, key: &str) -> String {
    v.as_map()
        .and_then(|m| m.iter().find(|(k, _)| val_str(k) == Some(key)))
        .and_then(|(_, val)| val_str(val))
        .unwrap_or("")
        .to_string()
}

fn get_bool(v: &Value, key: &str) -> bool {
    v.as_map()
        .and_then(|m| m.iter().find(|(k, _)| val_str(k) == Some(key)))
        .and_then(|(_, val)| val.as_bool())
        .unwrap_or(false)
}

/// Lista `(chave_como_string, valor)` de um Value-mapa. As chaves podem vir
/// inteiras (sessões) ou texto (jobs): normaliza tudo pra String.
fn map_entries(v: &Value) -> Vec<(String, Value)> {
    v.as_map()
        .map(|m| {
            m.iter()
                .map(|(k, val)| (key_to_string(k), val.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn key_to_string(k: &Value) -> String {
    val_str(k)
        .map(String::from)
        .or_else(|| k.as_u64().map(|n| n.to_string()))
        .or_else(|| k.as_i64().map(|n| n.to_string()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framing_round_trip() {
        // Monta o array de uma chamada e decodifica de volta: ordem e tipos batem.
        let msg = Value::Array(vec![
            Value::from("session.list"),
            Value::from("TOKEN"),
        ]);
        let mut buf = Vec::new();
        rmpv::encode::write_value(&mut buf, &msg).unwrap();
        let back = rmpv::decode::read_value(&mut &buf[..]).unwrap();
        let arr = back.as_array().unwrap();
        assert_eq!(arr[0].as_str(), Some("session.list"));
        assert_eq!(arr[1].as_str(), Some("TOKEN"));
    }

    #[test]
    fn parse_session_list_shape() {
        // Igual ao que o daemon devolve: mapa id(int) -> infos.
        let v = Value::Map(vec![(
            Value::from(3u64),
            Value::Map(vec![
                (Value::from("type"), Value::from("meterpreter")),
                (Value::from("tunnel_peer"), Value::from("10.0.0.5:4444")),
                (Value::from("info"), Value::from("WIN-ABC")),
            ]),
        )]);
        let rows: Vec<SessionRow> = map_entries(&v)
            .into_iter()
            .map(|(id, info)| SessionRow {
                id,
                kind: get_str(&info, "type"),
                peer: get_str(&info, "tunnel_peer"),
                info: get_str(&info, "info"),
            })
            .collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "3");
        assert_eq!(rows[0].kind, "meterpreter");
        assert_eq!(rows[0].peer, "10.0.0.5:4444");
    }

    #[test]
    fn reads_msgpack_binary_strings() {
        // O msf manda chaves/valores como `bin`, não `str`: get_str tem que ler os dois.
        let v = Value::Map(vec![(
            Value::Binary(b"token".to_vec()),
            Value::Binary(b"TEMPabc".to_vec()),
        )]);
        assert_eq!(get_str(&v, "token"), "TEMPabc");
    }

    #[test]
    fn random_pass_is_bounded() {
        // Regressão: ler /dev/urandom com read_exact (18 bytes), nunca fs::read (infinito).
        // Se voltar a ler sem limite, este teste trava/estoura em vez de retornar.
        let p = random_pass();
        assert_eq!(p.len(), 24); // base64 de 18 bytes
        assert!(!p.contains('+') && !p.contains('/') && !p.contains('='));
    }

    #[test]
    fn error_reply_is_err() {
        let v = Value::Map(vec![
            (Value::from("error"), Value::from(true)),
            (Value::from("error_message"), Value::from("nope")),
        ]);
        assert!(check_error(v).is_err());
    }
}
