use crate::w1_i02::ObligationScratchArena;
use crate::w1_i03::ScratchHandle;
use crate::w1_i13::ArenaError;
use crate::w1_i15::{force_epoch, inject_canary_corruption};

/// Executable trap proof obligation:
/// Every invalid epoch, corrupted canary, or u64::MAX epoch overflow fails closed without panic.
pub fn check_trap_obligation() -> Result<(), ArenaError> {
    let mut scratch = ObligationScratchArena::with_capacity(64)?;
    if !matches!(
        scratch.resolve(ScratchHandle::new(0, 0, 0)),
        Err(ArenaError::EpochMismatch { .. })
    ) {
        return Err(ArenaError::InvalidConfig);
    }
    inject_canary_corruption(&mut scratch, false, 0, 0xFF)?;
    if !matches!(scratch.verify_canaries(), Err(ArenaError::CanaryCorrupted { .. })) {
        return Err(ArenaError::InvalidConfig);
    }
    let mut s2 = ObligationScratchArena::with_capacity(64)?;
    force_epoch(&mut s2, u64::MAX);
    if !matches!(s2.reset(), Err(ArenaError::EpochOverflow)) {
        return Err(ArenaError::InvalidConfig);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_obligation_trap() {
        assert!(check_trap_obligation().is_ok());
    }
}
