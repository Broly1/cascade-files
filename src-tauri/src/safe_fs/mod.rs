//! Exclusão segura, usada pela Limpeza, pela Lixeira e por mover entre discos.

pub(crate) mod delete;
pub(crate) mod errors;
pub(crate) mod fsutil;
pub(crate) mod mounts;
pub(crate) mod trash;
pub(crate) mod walk;

#[cfg(test)]
mod tests;
