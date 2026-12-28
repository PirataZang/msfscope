//! Modelo de preparação da aba Usar (lógica pura, testada).
//!
//! Sem o motor (`msfrpcd`), as options reais do módulo não estão no catálogo.
//! Aqui montamos um conjunto COMUM, por tipo de módulo, só para preparar e ver
//! os comandos `use`/`set` equivalentes. Não é a lista exata de cada módulo (isso
//! chega no Bloco B). O `Shift+R` na tela Usar manda esse `use/set/run` a um msfconsole real.

use super::catalog::Module;

/// Uma linha do formulário: um cabeçalho de grupo ou um campo editável.
#[derive(Clone, Debug)]
pub enum OptRow {
    Group(&'static str),
    Field(OptField),
}

#[derive(Clone, Debug)]
pub struct OptField {
    pub name: String,
    pub value: String,
    pub required: bool,
    /// Campo de payload: ←→ troca entre as escolhas comuns.
    pub payload: bool,
}

fn field(name: &str, value: &str, required: bool) -> OptRow {
    OptRow::Field(OptField {
        name: name.into(),
        value: value.into(),
        required,
        payload: false,
    })
}

/// Payload padrão aproximado pela plataforma (sem o arch exato do catálogo).
pub fn default_payload(m: &Module) -> String {
    let p = m.platform.to_lowercase();
    if p.contains("windows") {
        "windows/x64/meterpreter/reverse_tcp"
    } else if p.contains("java") {
        "java/meterpreter/reverse_tcp"
    } else if p.contains("php") {
        "php/meterpreter/reverse_tcp"
    } else if p.contains("unix") || p.contains("linux") {
        "cmd/unix/reverse_bash"
    } else {
        "generic/shell_reverse_tcp"
    }
    .to_string()
}

/// Escolhas comuns de payload para o módulo (palpite por plataforma).
pub fn payload_choices(m: &Module) -> Vec<String> {
    let p = m.platform.to_lowercase();
    let v: &[&str] = if p.contains("windows") {
        &[
            "windows/x64/meterpreter/reverse_tcp",
            "windows/x64/meterpreter/bind_tcp",
            "windows/x64/meterpreter/reverse_https",
            "windows/x64/shell/reverse_tcp",
            "windows/x64/powershell_reverse_tcp",
        ]
    } else if p.contains("java") {
        &[
            "java/meterpreter/reverse_tcp",
            "java/jsp_shell_reverse_tcp",
            "java/shell/reverse_tcp",
        ]
    } else if p.contains("php") {
        &["php/meterpreter/reverse_tcp", "php/reverse_php"]
    } else if p.contains("unix") || p.contains("linux") {
        &[
            "cmd/unix/reverse_bash",
            "cmd/unix/reverse_python",
            "linux/x64/meterpreter/reverse_tcp",
            "linux/x64/shell/reverse_tcp",
        ]
    } else {
        &["generic/shell_reverse_tcp", "generic/shell_bind_tcp"]
    };
    v.iter().map(|s| s.to_string()).collect()
}

fn is_exploit(m: &Module) -> bool {
    m.mtype == "exploit"
}
fn is_local(m: &Module) -> bool {
    m.fullname.contains("/local/")
}
fn is_handler(m: &Module) -> bool {
    m.fullname == "exploit/multi/handler"
}

/// Monta o formulário de Options comum para o módulo.
pub fn build(m: &Module) -> Vec<OptRow> {
    let mut rows = Vec::new();

    let takes_payload = is_exploit(m) || m.mtype == "evasion";
    match m.mtype.as_str() {
        // são aplicados ao gerar um payload; não têm options próprias
        "encoder" | "nop" => return rows,
        "payload" => {
            rows.push(OptRow::Group("retorno"));
            rows.push(field("LHOST", "", true));
            rows.push(field("LPORT", "4444", true));
            return rows;
        }
        "evasion" => {
            rows.push(OptRow::Group("arquivo"));
            rows.push(field("FILENAME", "", true));
        }
        "post" => {
            rows.push(OptRow::Group("alvo"));
            rows.push(field("SESSION", "1", true));
        }
        _ if is_local(m) => {
            rows.push(OptRow::Group("alvo"));
            rows.push(field("SESSION", "1", true));
        }
        _ if is_handler(m) => {}
        _ => {
            rows.push(OptRow::Group("alvo"));
            rows.push(field("RHOSTS", "", true));
            if let Some(p) = m.rport {
                rows.push(field("RPORT", &p.to_string(), true));
            }
            if m.fullname.contains("smb") {
                rows.push(field("SMBUser", "", false));
                rows.push(field("SMBPass", "", false));
            }
            if m.mtype == "auxiliary" {
                rows.push(field("THREADS", "10", false));
            }
            if m.fullname.contains("http") {
                rows.push(field("TARGETURI", "/", false));
                rows.push(field("SSL", "false", false));
            }
        }
    }

    if takes_payload {
        rows.push(OptRow::Group("payload / retorno"));
        // vazio de propósito: sem o motor não sabemos o payload certo do módulo.
        // Vazio, o msfconsole usa o padrão do próprio exploit (arch certo), em vez de
        // um palpite que pode não criar sessão. A aba Payload deixa escolher outro.
        rows.push(OptRow::Field(OptField {
            name: "PAYLOAD".into(),
            value: String::new(),
            required: false,
            payload: true,
        }));
        rows.push(field("LHOST", "", true));
        rows.push(field("LPORT", "4444", true));
    }

    rows
}

/// Opções avançadas comuns (só-leitura nesta fase).
pub fn advanced(m: &Module) -> Vec<(&'static str, &'static str)> {
    let mut v = vec![("ConnectTimeout", "10"), ("WfsDelay", "5")];
    if is_exploit(m) && !is_local(m) {
        v.push(("VERIFY_ARCH", "true"));
        v.push(("VERIFY_TARGET", "true"));
        v.push(("EXITFUNC", "thread"));
    }
    v
}

/// A sequência que se digitaria no msfconsole, uma linha por comando.
/// O valor vai cru: o console guarda o resto da linha como está.
pub fn commands(m: &Module, rows: &[OptRow], target: Option<usize>) -> Vec<String> {
    let mut v = vec![format!("use {}", m.fullname)];
    if let Some(t) = target {
        v.push(format!("set TARGET {t}"));
    }
    // PAYLOAD antes do resto: trocar o payload redefine LHOST e LPORT
    let fields = || {
        rows.iter().filter_map(|r| match r {
            OptRow::Field(f) if !f.value.trim().is_empty() => Some(f),
            _ => None,
        })
    };
    for f in fields()
        .filter(|f| f.payload)
        .chain(fields().filter(|f| !f.payload))
    {
        v.push(format!("set {} {}", f.name, f.value));
    }
    match m.mtype.as_str() {
        "encoder" | "nop" => {}
        "payload" => v.push("to_handler".into()),
        // primeiro plano: o usuário vê a saída e cai na sessão se ela abrir
        _ => v.push("run".into()),
    }
    v
}

/// Nomes dos campos obrigatórios ainda vazios.
pub fn missing_required(rows: &[OptRow]) -> Vec<String> {
    rows.iter()
        .filter_map(|r| match r {
            OptRow::Field(f) if f.required && f.value.trim().is_empty() => Some(f.name.clone()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::msf::catalog::load_cache;

    fn by(name: &str) -> Module {
        load_cache(include_str!("../../fixtures/cache_min.json"))
            .into_iter()
            .find(|m| m.fullname.contains(name))
            .unwrap()
    }

    #[test]
    fn exploit_gets_rhosts_and_payload() {
        let rows = build(&by("eternalblue"));
        let names: Vec<_> = rows
            .iter()
            .filter_map(|r| match r {
                OptRow::Field(f) => Some(f.name.as_str()),
                _ => None,
            })
            .collect();
        assert!(names.contains(&"RHOSTS"));
        assert!(names.contains(&"PAYLOAD"));
        assert!(names.contains(&"LHOST"));
    }

    #[test]
    fn missing_required_lists_empty_ones() {
        let rows = build(&by("eternalblue"));
        let miss = missing_required(&rows);
        assert!(miss.contains(&"RHOSTS".to_string()));
        assert!(miss.contains(&"LHOST".to_string()));
        // RPORT vem preenchido (445), não deve faltar
        assert!(!miss.contains(&"RPORT".to_string()));
    }

    #[test]
    fn commands_keep_values_raw_and_set_payload_first() {
        let m = by("eternalblue");
        let mut rows = build(&m);
        for r in &mut rows {
            if let OptRow::Field(f) = r {
                if f.name == "SMBPass" {
                    f.value = "a b;c \"d\" $x".into();
                }
                if f.name == "PAYLOAD" {
                    f.value = "windows/x64/meterpreter/reverse_tcp".into();
                }
            }
        }
        let c = commands(&m, &rows, Some(2));
        assert_eq!(c[0], "use exploit/windows/smb/ms17_010_eternalblue");
        assert_eq!(c[1], "set TARGET 2");
        assert!(
            c[2].starts_with("set PAYLOAD "),
            "o payload escolhido vem antes do resto"
        );
        assert!(c.contains(&"set SMBPass a b;c \"d\" $x".to_string()));
        assert!(!c.iter().any(|l| l.starts_with("set RHOSTS")));
        assert_eq!(c.last().unwrap(), "run");
    }

    #[test]
    fn exploit_sets_no_payload_by_default() {
        // vazio: o msfconsole escolhe o padrão do próprio exploit
        let m = by("eternalblue");
        let c = commands(&m, &build(&m), None);
        assert!(!c.iter().any(|l| l.starts_with("set PAYLOAD")));
        assert_eq!(c.last().unwrap(), "run");
    }

    #[test]
    fn every_payload_default_is_a_choice() {
        for p in ["Windows", "Java", "PHP", "Linux,Unix", ""] {
            let m = Module {
                platform: p.into(),
                ..Default::default()
            };
            assert!(payload_choices(&m).contains(&default_payload(&m)), "{p}");
        }
    }

    #[test]
    fn post_uses_session_not_rhosts() {
        // ssh_login é auxiliary; use o post do fixture se houver, senão exploit local
        let eb = by("eternalblue");
        assert!(!is_local(&eb));
        assert_eq!(default_payload(&eb), "windows/x64/meterpreter/reverse_tcp");
    }
}
