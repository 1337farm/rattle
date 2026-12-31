#![forbid(unsafe_code)]

use crate::w5l_i01::{Keyed, TreeMode};
use crate::w5l_i02::Tree;

/// Port module W5l-I14 verification descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleW5lI14 {
    pub module_index: u32,
}

impl ModuleW5lI14 {
    pub const INDEX: u32 = 14;

    pub fn new() -> Self {
        Self { module_index: 14 }
    }

    pub fn key_tree(&self, tree: &Tree, mode: TreeMode) -> usize {
        let mut k = Keyed::new(Some(0), mode);
        tree.key(&mut k, mode);
        k.bytes.len()
    }
}

impl Default for ModuleW5lI14 {
    fn default() -> Self {
        Self::new()
    }
}
