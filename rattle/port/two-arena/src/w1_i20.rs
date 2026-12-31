use crate::w1_i13::ArenaError;
use crate::w1_i19::contract_manifest;

/// Structural review gate asserting normative contract constants before release.
pub fn verify_review_gate() -> Result<(), ArenaError> {
    let m = contract_manifest();
    if m.canary_bytes != 64 || m.canary_word != 0xDEAD_BEEF || m.initial_epoch != 1 {
        return Err(ArenaError::InvalidConfig);
    }
    if m.max_persistent_entries != i32::MAX as u32 {
        return Err(ArenaError::InvalidConfig);
    }
    Ok(())
}
