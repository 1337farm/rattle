use std::collections::HashMap;
use std::sync::RwLock;

use crate::w1_i01::{PersistentConfig, PersistentId, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i03::ScratchHandle;
use crate::w1_i06::deep_copy_into;
use crate::w1_i08::Published;
use crate::w1_i13::ArenaError;

/// Candidate A baseline arena using `HashMap<Vec<u8>, PersistentId>` for ABBA comparison
/// against Candidate B (`PersistentSessionArena` with flat packed-u64 `DedupIndex`).
#[derive(Debug)]
pub struct BaselineHashMapArena {
    published: Published,
    state: RwLock<(HashMap<Vec<u8>, PersistentId>, Vec<Vec<u8>>)>,
    max_entries: u32,
}

impl BaselineHashMapArena {
    pub fn new(config: PersistentConfig) -> Result<Self, ArenaError> {
        if config.max_entries == 0 {
            return Err(ArenaError::InvalidConfig);
        }
        Ok(Self {
            published: Published::new(0),
            state: RwLock::new((
                HashMap::with_capacity(config.initial_hash_cap),
                Vec::new(),
            )),
            max_entries: config.max_entries,
        })
    }

    pub fn intern(&self, bytes: &[u8]) -> Result<PersistentId, ArenaError> {
        let mut guard = self.state.write().map_err(|_| ArenaError::LockPoisoned)?;
        if let Some(&id) = guard.0.get(bytes) {
            return Ok(id);
        }
        let cur = guard.1.len();
        if cur >= self.max_entries as usize {
            return Err(ArenaError::IdSpaceExhausted {
                max: self.max_entries,
            });
        }
        let id = PersistentId(u32::try_from(cur).map_err(|_| ArenaError::Overflow)?);
        let owned = bytes.to_vec();
        guard.0.insert(owned.clone(), id);
        guard.1.push(owned);
        self.published.store_release(guard.1.len())?;
        Ok(id)
    }

    pub fn published_len(&self) -> usize {
        self.published.load_acquire()
    }
}

/// Zero-reallocation promotion fast-path reusing a caller-owned scratch copy buffer.
pub fn promote_reusing_buf(
    scratch: &ObligationScratchArena,
    handle: ScratchHandle,
    persistent: &PersistentSessionArena,
    tmp_buf: &mut Vec<u8>,
) -> Result<PersistentId, ArenaError> {
    deep_copy_into(scratch, handle, tmp_buf)?;
    persistent.intern(tmp_buf)
}
