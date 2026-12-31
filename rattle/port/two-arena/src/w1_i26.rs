use crate::w1_i01::{PersistentConfig, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i05::promote;
use crate::w1_i10::verify_memory_invariants;
use crate::w1_i11::BaselineHashMapArena;
use crate::w1_i13::ArenaError;

pub fn run_property_invariants() -> Result<usize, ArenaError> {
    let cfg = PersistentConfig {
        max_bytes: 1024 * 1024,
        max_entries: 4096,
        initial_hash_cap: 32,
        chunk_bytes: 256,
        hash_seed: 0xABCD_EF01,
    };
    let fast = PersistentSessionArena::new(cfg)?;
    let base = BaselineHashMapArena::new(cfg)?;
    let mut scratch = ObligationScratchArena::with_capacity(1024)?;

    for i in 0u32..500 {
        let key = format!("prop_term_{}", i % 97);
        let h = scratch.alloc(key.as_bytes())?;
        let id_fast = promote(&scratch, h, &fast)?;
        let id_base = base.intern(key.as_bytes())?;
        if id_fast != id_base {
            return Err(ArenaError::InvalidConfig);
        }
        let report = verify_memory_invariants(&scratch, &fast)?;
        if report.canary_bytes != 64 || report.persistent_published != base.published_len() {
            return Err(ArenaError::InvalidConfig);
        }
        scratch.reset()?;
    }
    Ok(500)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_invariants_and_baseline_parity() {
        assert_eq!(run_property_invariants().unwrap(), 500);
    }
}
