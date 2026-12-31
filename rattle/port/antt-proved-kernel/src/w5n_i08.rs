#![forbid(unsafe_code)]

use crate::w5n_i01::{Advice, KernelErr, KernelMode, Level};

/// Port module W5n-I08 verification descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleW5nI08 {
    pub module_index: u32,
}

impl ModuleW5nI08 {
    pub const INDEX: u32 = 8;

    pub fn new() -> Self {
        Self { module_index: 8 }
    }

    pub fn check_succ_strict(&self, base: u64, mode: KernelMode) -> Result<bool, KernelErr> {
        let mut adv = Advice::new(100);
        let u = Level::constant(base);
        let s = u.succ(mode, &mut adv)?;
        Ok(!Level::at_most(&s, &u))
    }
}

impl Default for ModuleW5nI08 {
    fn default() -> Self {
        Self::new()
    }
}
