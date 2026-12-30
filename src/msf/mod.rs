//! Lógica pura do lado do Metasploit: catálogo, rank, busca e favoritos.
//! Sem rede, sem processo (exceto favorites, que grava em disco).

pub mod catalog;
pub mod favorites;
pub mod options;
pub mod rank;
pub mod search;
pub mod venom;
