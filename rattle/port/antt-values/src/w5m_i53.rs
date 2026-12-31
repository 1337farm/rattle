#![forbid(unsafe_code)]

use crate::w5m_i01::{EvalMode, Limit, Meter};
use crate::w5m_i02::Subst;
use crate::w5m_i04::Tm;
use crate::w5m_i05::EvalEngine;

/// Port module W5m-I53 verification descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleW5mI53 {
    pub module_index: u32,
}

impl ModuleW5mI53 {
    pub const INDEX: u32 = 53;

    pub fn new() -> Self {
        Self { module_index: 53 }
    }

    pub fn eval_term(
        &self,
        engine: &mut EvalEngine,
        tm: &Tm,
        scope: Option<u32>,
        subst: &Subst,
        mode: EvalMode,
    ) -> Result<u64, Limit> {
        let mut meter = Meter::new(50_000, 64);
        engine.eval_and_readback(tm, scope, subst, mode, &mut meter)
    }
}

impl Default for ModuleW5mI53 {
    fn default() -> Self {
        Self::new()
    }
}
