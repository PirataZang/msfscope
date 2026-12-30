//! Lógica do lado do Metasploit: catálogo, rank, busca e favoritos (puros),
//! mais `rpc`, que fala com um msfrpcd vivo por MessagePack-RPC.

pub mod catalog;
pub mod favorites;
pub mod options;
pub mod rank;
pub mod rpc;
pub mod search;
