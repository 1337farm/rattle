use std::sync::Arc;

use crate::w1_i01::{PersistentId, PersistentSessionArena};
use crate::w1_i13::ArenaError;

/// Read-only concurrent snapshot view bound to a monotonic `published_len` watermark.
#[derive(Debug, Clone)]
pub struct ReaderSnapshot {
    arena: Arc<PersistentSessionArena>,
    visible_len: usize,
}

impl ReaderSnapshot {
    pub fn capture(arena: Arc<PersistentSessionArena>) -> Self {
        let visible_len = arena.published_len();
        Self { arena, visible_len }
    }

    #[inline]
    pub fn visible_len(&self) -> usize {
        self.visible_len
    }

    pub fn get(&self, id: PersistentId) -> Result<Vec<u8>, ArenaError> {
        if (id.0 as usize) >= self.visible_len {
            return Err(ArenaError::UnpublishedId {
                id: id.0,
                published: self.visible_len,
            });
        }
        self.arena.get(id)
    }
}
