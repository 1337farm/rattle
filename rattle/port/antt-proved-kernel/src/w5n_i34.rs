#![forbid(unsafe_code)]

use crate::w5n_i01::{Advice, KernelErr, KernelMode, Level};

/// Port module W5n-I34 verification descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleW5nI34 {
    pub module_index: u32,
}

impl ModuleW5nI34 {
    pub const INDEX: u32 = 34;

    pub fn new() -> Self {
        Self { module_index: 34 }
    }

    pub fn check_succ_strict(&self, base: u64, mode: KernelMode) -> Result<bool, KernelErr> {
        let mut adv = Advice::new(100);
        let u = Level::constant(base);
        let s = u.succ(mode, &mut adv)?;
        Ok(!Level::at_most(&s, &u))
    }
}

impl Default for ModuleW5nI34 {
    fn default() -> Self {
        Self::new()
    }
}
