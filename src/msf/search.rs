//! Busca e filtros sobre o catálogo (lógica pura).

use super::catalog::Module;
use super::rank::rank_name;

#[derive(Clone, Debug, Default)]
pub struct Filters {
    /// Tipo exato ("exploit"...) ou None para todos.
    pub mtype: Option<String>,
    /// Plataforma que precisa aparecer no campo platform.
    pub platform: Option<String>,
    /// Rank mínimo (inclusive).
    pub rank_min: Option<i64>,
    /// Exige que o módulo tenha check.
    pub check_only: bool,
    /// Ano de disclosure mínimo.
    pub year_min: Option<i32>,
}

impl Filters {
    pub fn is_empty(&self) -> bool {
        self.mtype.is_none()
            && self.platform.is_none()
            && self.rank_min.is_none()
            && !self.check_only
            && self.year_min.is_none()
    }

    fn keeps(&self, m: &Module) -> bool {
        if let Some(t) = &self.mtype
            && &m.mtype != t
        {
            return false;
        }
        if let Some(p) = &self.platform
            && !m.platform.to_lowercase().contains(&p.to_lowercase())
        {
            return false;
        }
        if let Some(r) = self.rank_min
            && m.rank < r
        {
            return false;
        }
        if self.check_only && !m.check {
            return false;
        }
        if let Some(y) = self.year_min
            && m.year.map(|my| my < y).unwrap_or(true)
        {
            return false;
        }
        true
    }
}

/// Todas as palavras da busca precisam casar. Aceita os operadores do `search`
/// do msfconsole: `type:`, `platform:`, `cve:`, `port:`, `rank:` e `name:`.
fn matches(m: &Module, q: &str) -> bool {
    q.to_lowercase().split_whitespace().all(|w| {
        let has = |s: &str, v: &str| s.to_lowercase().contains(v);
        match w.split_once(':') {
            Some(("type", v)) => m.mtype.starts_with(v),
            Some(("platform", v)) => has(&m.platform, v),
            Some(("cve", v)) => m
                .cve_list()
                .iter()
                .any(|c| has(c.trim_start_matches("CVE-"), v)),
            Some(("port", v)) => m.rport.is_some_and(|p| p.to_string() == v),
            Some(("rank", v)) => rank_name(m.rank).starts_with(v),
            Some(("name", v)) => has(&m.fullname, v) || has(&m.name, v),
            _ => word(m, w),
        }
    })
}

/// Casa uma palavra com nome, fullname, descrição, referências (CVE) ou porta.
fn word(m: &Module, q: &str) -> bool {
    if let Ok(port) = q.parse::<i64>()
        && m.rport == Some(port)
    {
        return true;
    }
    m.fullname.to_lowercase().contains(q)
        || m.name.to_lowercase().contains(q)
        || m.description.to_lowercase().contains(q)
        || m.references.iter().any(|r| r.to_lowercase().contains(q))
}

/// Peso de relevância: acerto no nome/fullname vem antes do resto.
fn score(m: &Module, q: &str) -> u8 {
    let (full, name) = (m.fullname.to_lowercase(), m.name.to_lowercase());
    let hit = q
        .to_lowercase()
        .split_whitespace()
        .filter(|w| !w.contains(':'))
        .all(|w| full.contains(w) || name.contains(w));
    u8::from(!hit)
}

/// Índices dos módulos que passam na busca e nos filtros, ordenados por
/// relevância e depois por fullname.
pub fn search(mods: &[Module], query: &str, f: &Filters) -> Vec<usize> {
    let mut hits: Vec<usize> = mods
        .iter()
        .enumerate()
        .filter(|(_, m)| f.keeps(m) && matches(m, query))
        .map(|(i, _)| i)
        .collect();
    hits.sort_by_cached_key(|&i| (score(&mods[i], query), mods[i].fullname.clone()));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::msf::catalog::load_cache;

    fn fixture() -> Vec<Module> {
        load_cache(include_str!("../../fixtures/cache_min.json"))
    }

    #[test]
    fn by_name_cve_and_port() {
        let m = fixture();
        let hit = |q: &str| search(&m, q, &Filters::default());
        assert_eq!(hit("eternalblue").len(), 1);
        assert_eq!(hit("CVE-2017-0144").len(), 1);
        assert_eq!(hit("445").len(), 1);
    }

    #[test]
    fn words_combine_and_msf_operators_work() {
        let m = fixture();
        let hit = |q: &str| search(&m, q, &Filters::default()).len();
        assert_eq!(hit("windows eternalblue"), 1);
        assert_eq!(hit("type:exploit cve:2017"), 1);
        assert_eq!(hit("port:445"), 1);
        assert_eq!(hit("type:auxiliary eternalblue"), 0);
    }

    #[test]
    fn filters_narrow() {
        let m = fixture();
        let only_exploit = Filters {
            mtype: Some("exploit".into()),
            ..Default::default()
        };
        assert!(
            search(&m, "", &only_exploit)
                .iter()
                .all(|&i| m[i].mtype == "exploit")
        );
        let great = Filters {
            rank_min: Some(500),
            ..Default::default()
        };
        assert!(search(&m, "", &great).iter().all(|&i| m[i].rank >= 500));
    }

    #[test]
    fn empty_returns_all() {
        let m = fixture();
        assert_eq!(search(&m, "", &Filters::default()).len(), m.len());
    }
}
