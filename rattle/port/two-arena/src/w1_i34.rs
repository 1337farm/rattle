use crate::w1_i01::{PersistentConfig, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i05::promote;
use crate::w1_i10::verify_memory_invariants;
use crate::w1_i13::ArenaError;

/// Executable invariant proof obligation:
/// Head/tail 64-byte 0xDEADBEEF canaries and monotonic publication hold across every step.
pub fn check_invariant_obligation() -> Result<(), ArenaError> {
    let persistent = PersistentSessionArena::new(PersistentConfig::default())?;
    let mut scratch = ObligationScratchArena::with_capacity(256)?;
    let mut prev_pub = 0usize;
    let mut prev_epoch = scratch.epoch();
    for i in 0u32..32 {
        let term = format!("inv_{i}");
        let h = scratch.alloc(term.as_bytes())?;
        let _ = promote(&scratch, h, &persistent)?;
        let rep = verify_memory_invariants(&scratch, &persistent)?;
        if rep.persistent_published < prev_pub || rep.scratch_epoch < prev_epoch {
            return Err(ArenaError::InvalidConfig);
        }
        prev_pub = rep.persistent_published;
        prev_epoch = scratch.reset()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_obligation_invariants() {
        assert!(check_invariant_obligation().is_ok());
    }
}
