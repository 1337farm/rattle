use crate::w1_i01::{PersistentConfig, PersistentId, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i03::ScratchHandle;
use crate::w1_i05::promote;
use crate::w1_i13::ArenaError;

/// Unified facade pairing a `PersistentSessionArena` with an `ObligationScratchArena`.
#[derive(Debug)]
pub struct TwoArenaSession {
    pub persistent: PersistentSessionArena,
    pub scratch: ObligationScratchArena,
}

impl TwoArenaSession {
    pub fn new(persistent_cfg: PersistentConfig, scratch_cap: usize) -> Result<Self, ArenaError> {
        Ok(Self {
            persistent: PersistentSessionArena::new(persistent_cfg)?,
            scratch: ObligationScratchArena::with_capacity(scratch_cap)?,
        })
    }

    pub fn alloc_scratch(&mut self, bytes: &[u8]) -> Result<ScratchHandle, ArenaError> {
        self.scratch.alloc(bytes)
    }

    pub fn promote_handle(&self, handle: ScratchHandle) -> Result<PersistentId, ArenaError> {
        promote(&self.scratch, handle, &self.persistent)
    }

    pub fn end_obligation(&mut self) -> Result<u64, ArenaError> {
        self.scratch.reset()
    }
}
