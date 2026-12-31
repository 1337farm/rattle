use crate::w1_i01::{MAX_PERSISTENT_ENTRIES, PersistentSessionArena};
use crate::w1_i02::{CANARY_BYTES, ObligationScratchArena};
use crate::w1_i13::ArenaError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvariantReport {
    pub canary_bytes: usize,
    pub scratch_epoch: u64,
    pub scratch_used: usize,
    pub scratch_cap: usize,
    pub persistent_published: usize,
    pub persistent_bytes: usize,
}

pub fn verify_memory_invariants(
    scratch: &ObligationScratchArena,
    persistent: &PersistentSessionArena,
) -> Result<InvariantReport, ArenaError> {
    scratch.verify_canaries()?;
    if scratch.used() > scratch.capacity() {
        return Err(ArenaError::CapacityExceeded {
            requested: scratch.used(),
            cap: scratch.capacity(),
        });
    }
    if scratch.epoch() == 0 {
        return Err(ArenaError::EpochMismatch {
            expected: 1,
            actual: 0,
        });
    }
    let stats = persistent.stats()?;
    if stats.published_entries > MAX_PERSISTENT_ENTRIES as usize {
        return Err(ArenaError::IdSpaceExhausted {
            max: MAX_PERSISTENT_ENTRIES,
        });
    }
    if stats.total_bytes > persistent.config().max_bytes {
        return Err(ArenaError::CapacityExceeded {
            requested: stats.total_bytes,
            cap: persistent.config().max_bytes,
        });
    }
    Ok(InvariantReport {
        canary_bytes: CANARY_BYTES,
        scratch_epoch: scratch.epoch(),
        scratch_used: scratch.used(),
        scratch_cap: scratch.capacity(),
        persistent_published: stats.published_entries,
        persistent_bytes: stats.total_bytes,
    })
}
