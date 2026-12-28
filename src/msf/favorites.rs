//! Favoritos: uma lista de fullnames num arquivo em Documentos/msfscope.
//! I/O isolado aqui; o resto do msf:: é puro.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::util;

const FILE: &str = "favoritos.txt";

/// Pasta Documentos/msfscope do usuário (respeita SUDO_USER), criando se preciso.
pub fn favorites_dir() -> Option<PathBuf> {
    let docs = util::documents_dir()?;
    Some(docs.join("msfscope"))
}

pub fn load(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join(FILE))
        .map(|s| {
            s.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn save(dir: &Path, list: &[String]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join(FILE);
    fs::write(&path, list.join("\n"))?;
    util::give_back(&path);
    util::give_back(dir);
    Ok(())
}

/// Liga/desliga o favorito. Devolve o novo estado (true = agora é favorito).
pub fn toggle(dir: &Path, fullname: &str) -> io::Result<bool> {
    let mut list = load(dir);
    let now_fav = if let Some(pos) = list.iter().position(|x| x == fullname) {
        list.remove(pos);
        false
    } else {
        list.push(fullname.to_string());
        true
    };
    save(dir, &list)?;
    Ok(now_fav)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_round_trip() {
        let dir = std::env::temp_dir().join(format!("msfscope-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let name = "exploit/windows/smb/ms17_010_eternalblue";
        assert!(toggle(&dir, name).unwrap(), "primeiro toggle vira favorito");
        assert_eq!(load(&dir), vec![name.to_string()]);
        assert!(!toggle(&dir, name).unwrap(), "segundo toggle remove");
        assert!(load(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
