use crate::w1_i01::{PersistentConfig, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i13::ArenaError;

/// Variant boundary conditions: exact-capacity fills, 1-byte overflow rejection,
/// and max_entries enforcement.
pub fn run_variant_boundaries() -> Result<usize, ArenaError> {
    let mut scratch = ObligationScratchArena::with_capacity(16)?;
    let h = scratch.alloc(&[0xABu8; 16])?;
    if scratch.resolve(h)?.len() != 16 {
        return Err(ArenaError::InvalidConfig);
    }
    if scratch.alloc(b"1").is_ok() {
        return Err(ArenaError::InvalidConfig);
    }
    scratch.verify_canaries()?;

    let persistent = PersistentSessionArena::new(PersistentConfig {
        max_bytes: 10,
        max_entries: 2,
        initial_hash_cap: 4,
        chunk_bytes: 8,
        hash_seed: 1,
    })?;
    let _ = persistent.intern(b"12345")?;
    let _ = persistent.intern(b"67890")?;
    if persistent.intern(b"x").is_ok() {
        return Err(ArenaError::InvalidConfig);
    }
    Ok(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_boundary_conditions() {
        assert_eq!(run_variant_boundaries().unwrap(), 4);
    }
}
