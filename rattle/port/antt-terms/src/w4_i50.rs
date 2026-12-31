#![forbid(unsafe_code)]

use crate::w4_i01::{Resource, TermsMode, TmId};
use crate::w4_i02::Level;
use crate::w4_i03::{Terms, Tm};

/// Port module W4-I50 verification descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleW4I50 {
    pub module_index: u32,
}

impl ModuleW4I50 {
    pub const INDEX: u32 = 50;

    pub fn new() -> Self {
        Self { module_index: 50 }
    }

    pub fn intern_const_type(&self, terms: &mut Terms, c: u64) -> Result<TmId, Resource> {
        let lvl = Level::constant(c).ok_or(Resource::LevelOverflow)?;
        let lid = terms.intern_level(lvl)?;
        terms.add(Tm::Type(lid))
    }

    pub fn default_mode(&self) -> TermsMode {
        TermsMode::FastIntern
    }
}

impl Default for ModuleW4I50 {
    fn default() -> Self {
        Self::new()
    }
}
