use crate::w1_i01::PersistentSessionArena;
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i13::ArenaError;

/// Rollback checkpoint recording the monotonic persistent watermark and scratch epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollbackCheckpoint {
    pub published_len: usize,
    pub scratch_epoch: u64,
}

impl RollbackCheckpoint {
    pub fn capture(persistent: &PersistentSessionArena, scratch: &ObligationScratchArena) -> Self {
        Self {
            published_len: persistent.published_len(),
            scratch_epoch: scratch.epoch(),
        }
    }

    /// Discards uncommitted obligation scratch state while guaranteeing persistent
    /// monotonicity has not regressed.
    pub fn rollback_scratch(
        &self,
        persistent: &PersistentSessionArena,
        scratch: &mut ObligationScratchArena,
    ) -> Result<u64, ArenaError> {
        let cur_pub = persistent.published_len();
        if cur_pub < self.published_len {
            return Err(ArenaError::MonotonicityViolation {
                previous: self.published_len,
                attempted: cur_pub,
            });
        }
        scratch.reset()
    }
}
