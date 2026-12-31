use crate::w1_i02::ObligationScratchArena;
use crate::w1_i13::ArenaError;

/// Deterministic test hooks used by unit, property, chaos, and variant suites.
pub fn force_epoch(scratch: &mut ObligationScratchArena, epoch: u64) {
    scratch.set_epoch_internal(epoch);
}

pub fn inject_canary_corruption(
    scratch: &mut ObligationScratchArena,
    tail: bool,
    rel_offset: usize,
    byte: u8,
) -> Result<(), ArenaError> {
    scratch.corrupt_canary_internal(tail, rel_offset, byte)
}
