//! Utilitários: sanitização de texto externo, quebra de linha e pastas do usuário.
//! Portado do nscope (mesmas regras de segurança de texto).

use std::path::PathBuf;

fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
        | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E007F}')
}

fn clean_char(c: char) -> char {
    match c {
        '\t' => ' ',
        c if c.is_control() || is_invisible(c) => '·',
        c => c,
    }
}

/// Texto de uma linha só, seguro para desenhar: controles, ESC, bidi e largura
/// zero neutralizados. Texto vindo do MSF nunca injeta escapes no terminal.
pub fn clean(s: &str) -> String {
    s.chars().map(clean_char).collect()
}

/// Igual a [`clean`], mas preserva `\n`; `\r` é descartado.
pub fn clean_multiline(s: &str) -> String {
    s.chars()
        .filter(|&c| c != '\r')
        .map(|c| if c == '\n' { c } else { clean_char(c) })
        .collect()
}

/// Quebra `s` em linhas de no máximo `width` colunas (por palavras; palavras longas são cortadas).
pub fn wrap(s: &str, width: usize) -> Vec<String> {
    use unicode_width::UnicodeWidthChar;
    let width = width.max(1);
    let mut out = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        let mut w = 0usize;
        for word in para.split(' ') {
            let ww: usize = word.chars().map(|c| c.width().unwrap_or(0)).sum();
            if w > 0 && w + 1 + ww <= width {
                line.push(' ');
                line.push_str(word);
                w += 1 + ww;
                continue;
            }
            if w > 0 {
                out.push(std::mem::take(&mut line));
                w = 0;
            }
            if ww <= width {
                line.push_str(word);
                w = ww;
            } else {
                for ch in word.chars() {
                    let cw = ch.width().unwrap_or(0);
                    if w + cw > width {
                        out.push(std::mem::take(&mut line));
                        w = 0;
                    }
                    line.push(ch);
                    w += cw;
                }
            }
        }
        out.push(line);
    }
    out
}

/// Corta `s` em `width` colunas, pondo `…` no fim quando sobra.
pub fn truncate(s: &str, width: usize) -> String {
    use unicode_width::UnicodeWidthChar;
    let total: usize = s.chars().map(|c| c.width().unwrap_or(0)).sum();
    if total <= width {
        return s.to_string();
    }
    let mut out = String::new();
    let mut w = 0;
    for c in s.chars() {
        let cw = c.width().unwrap_or(0);
        if w + cw + 1 > width {
            break;
        }
        out.push(c);
        w += cw;
    }
    out.push('…');
    out
}

/// Devolve o arquivo ao usuário do sudo (senão ficaria com dono root). Sem sudo, nada.
pub fn give_back(path: &std::path::Path) {
    #[cfg(unix)]
    {
        let id = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok());
        if let (Some(u), Some(g)) = (id("SUDO_UID"), id("SUDO_GID")) {
            let _ = std::os::unix::fs::chown(path, Some(u), Some(g));
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Pasta pessoal de quem abriu o app (respeita SUDO_USER lido do /etc/passwd).
pub fn user_home() -> Option<PathBuf> {
    #[cfg(unix)]
    if let Ok(u) = std::env::var("SUDO_USER")
        && !u.is_empty()
        && u != "root"
    {
        let from_passwd = std::fs::read_to_string("/etc/passwd").ok().and_then(|p| {
            p.lines().find_map(|l| {
                let f: Vec<&str> = l.split(':').collect();
                (f.len() > 5 && f[0] == u).then(|| PathBuf::from(f[5]))
            })
        });
        let guess = [format!("/home/{u}"), format!("/Users/{u}")]
            .into_iter()
            .map(PathBuf::from)
            .find(|p| p.is_dir());
        if let Some(h) = from_passwd.or(guess) {
            return Some(h);
        }
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Pasta de documentos do usuário: `Documentos` se existir, senão `Documents`, senão o home.
pub fn documents_dir() -> Option<PathBuf> {
    let home = user_home()?;
    for name in ["Documentos", "Documents"] {
        let p = home.join(name);
        if p.is_dir() {
            return Some(p);
        }
    }
    Some(home)
}

/// Caminho do cache de módulos do Metasploit do usuário.
pub fn cache_path() -> Option<PathBuf> {
    Some(user_home()?.join(".msf4/store/modules_metadata.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_neutraliza_escapes() {
        assert_eq!(clean("x\x1by"), "x·y");
        assert_eq!(clean("a\tb"), "a b");
        assert!(!clean("a\x1b[2Jb\x07c").chars().any(|c| c.is_control()));
    }

    #[test]
    fn wrap_e_truncate() {
        assert_eq!(
            wrap("um dois tres quatro", 9),
            ["um dois", "tres", "quatro"]
        );
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate("abc", 4), "abc");
    }
}
