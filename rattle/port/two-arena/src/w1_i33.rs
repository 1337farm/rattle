use crate::w1_i01::{PersistentConfig, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i05::promote;
use crate::w1_i13::ArenaError;

/// Executable soundness proof obligation:
/// For all promoted handles h, after any number of subsequent scratch resets,
/// persistent.get(promote(h)) == original_bytes and scratch.resolve(h) fails closed.
pub fn check_soundness_obligation() -> Result<(), ArenaError> {
    let persistent = PersistentSessionArena::new(PersistentConfig::default())?;
    let mut scratch = ObligationScratchArena::with_capacity(256)?;
    let bytes = b"soundness_proof_term";
    let h = scratch.alloc(bytes)?;
    let id = promote(&scratch, h, &persistent)?;
    for _ in 0..8 {
        scratch.reset()?;
        if scratch.resolve(h).is_ok() {
            return Err(ArenaError::InvalidConfig);
        }
        if persistent.get(id)?.as_slice() != bytes {
            return Err(ArenaError::InvalidConfig);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_obligation_soundness() {
        assert!(check_soundness_obligation().is_ok());
    }
}
