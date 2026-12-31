use crate::w1_i01::{PersistentId, PersistentSessionArena};
use crate::w1_i13::ArenaError;

/// Compatibility adapter matching the read/len/push surface of `antt-appendvec`.
pub trait AppendVecCompat: std::fmt::Debug {
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn push_bytes(&self, bytes: &[u8]) -> Result<PersistentId, ArenaError>;
    fn get_bytes(&self, id: PersistentId) -> Result<Vec<u8>, ArenaError>;
}

impl AppendVecCompat for PersistentSessionArena {
    fn len(&self) -> usize {
        self.published_len()
    }

    fn push_bytes(&self, bytes: &[u8]) -> Result<PersistentId, ArenaError> {
        self.intern(bytes)
    }

    fn get_bytes(&self, id: PersistentId) -> Result<Vec<u8>, ArenaError> {
        self.get(id)
    }
}
