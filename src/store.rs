//! O que o usuário salva em Documentos/msfscope: tabelas simples separadas por
//! tab e os scripts `.rc`. Sem pasta (testes), tudo fica só na memória.

use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::util;

pub const NOTES: &str = "notas.txt";
pub const HOSTS: &str = "hosts.txt";
pub const SETG: &str = "setg.txt";
pub const RECENTS: &str = "recentes.txt";
pub const WORKSPACES: &str = "workspaces.txt";
pub const PREFS: &str = "preferencias.txt";

#[derive(Clone, Debug, Default)]
pub struct Store {
    pub dir: Option<PathBuf>,
}

impl Store {
    /// Linhas do arquivo, cada uma já separada em colunas.
    pub fn rows(&self, file: &str) -> Vec<Vec<String>> {
        let Some(dir) = &self.dir else {
            return Vec::new();
        };
        fs::read_to_string(dir.join(file))
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.split('\t').map(util::clean).collect())
            .collect()
    }

    pub fn save(&self, file: &str, rows: &[Vec<String>]) -> io::Result<()> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        fs::create_dir_all(dir)?;
        let text: String = rows
            .iter()
            .map(|r| {
                let cols: Vec<String> = r.iter().map(|c| util::clean(c)).collect();
                cols.join("\t") + "\n"
            })
            .collect();
        let path = dir.join(file);
        fs::write(&path, text)?;
        util::give_back(&path);
        util::give_back(dir);
        Ok(())
    }

    pub fn scripts_dir(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join("scripts"))
    }

    /// Scripts `.rc` da pasta, em ordem de nome.
    pub fn scripts(&self) -> Vec<(String, String)> {
        let Some(Ok(entries)) = self.scripts_dir().map(fs::read_dir) else {
            return Vec::new();
        };
        let mut out: Vec<(String, String)> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                if !name.ends_with(".rc") {
                    return None;
                }
                Some((name, fs::read_to_string(e.path()).ok()?))
            })
            .collect();
        out.sort();
        out
    }

    /// Acrescenta `text` ao fim do script, criando o arquivo se faltar.
    pub fn append_script(&self, name: &str, text: &str) -> io::Result<()> {
        let Some(dir) = self.scripts_dir() else {
            return Ok(());
        };
        fs::create_dir_all(&dir)?;
        let path = dir.join(name);
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?
            .write_all(text.as_bytes())?;
        util::give_back(&path);
        util::give_back(&dir);
        Ok(())
    }
}

/// Nome de script seguro: sem barra nem ponto inicial, sempre terminado em `.rc`.
pub fn script_name(raw: &str) -> Option<String> {
    let base: String = raw
        .trim()
        .trim_end_matches(".rc")
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    let base = base.trim_matches(['.', '-']).to_string();
    (!base.is_empty()).then(|| base + ".rc")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_append() {
        let dir = std::env::temp_dir().join(format!("msfscope-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let s = Store {
            dir: Some(dir.clone()),
        };
        s.save(NOTES, &[vec!["a/b".into(), "com\ttab\ne linha".into()]])
            .unwrap();
        assert_eq!(s.rows(NOTES), vec![vec!["a/b", "com tab·e linha"]]);
        s.append_script("x.rc", "use a\n").unwrap();
        s.append_script("x.rc", "use b\n").unwrap();
        assert_eq!(s.scripts(), vec![("x.rc".into(), "use a\nuse b\n".into())]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn script_names_cannot_escape_the_folder() {
        assert_eq!(script_name("../../etc/passwd").unwrap(), "etc-passwd.rc");
        assert_eq!(script_name("web lab.rc").unwrap(), "web-lab.rc");
        assert_eq!(script_name(" .. "), None);
    }
}
