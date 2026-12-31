#![forbid(unsafe_code)]

use crate::w5k_i01::{EngineMode, Meter, Slot, Stop, TypeInfo, Why};
use crate::w5k_i02::Alive;
use crate::w5k_i07::{compile_matrix, outcome_checksum, CompileOutcome};

/// Port module W5k-I48 verification descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleW5kI48 {
    pub module_index: u32,
}

impl ModuleW5kI48 {
    pub const INDEX: u32 = 48;

    pub fn new() -> Self {
        Self { module_index: 48 }
    }

    pub fn verify_matrix(
        &self,
        rows: Vec<Alive>,
        slots: Vec<Slot>,
        types: Vec<TypeInfo>,
        mode: EngineMode,
    ) -> (CompileOutcome, u64) {
        let out = compile_matrix(rows, slots, types, mode, 50_000, 64);
        let sum = outcome_checksum(&out);
        (out, sum)
    }

    pub fn check_meter_budget(&self, steps: u32) -> Result<Stop, Why> {
        let mut m = Meter::new(steps, 16);
        m.tick()?;
        Ok(Stop::Go)
    }
}

impl Default for ModuleW5kI48 {
    fn default() -> Self {
        Self::new()
    }
}
