//! W3-I13: Memory invariant checker for `AppendVec`.
use crate::w3_i01::{AppendVecError, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryInvariantReport {
    pub len: usize,
    pub capacity: usize,
    pub committed_chunks: usize,
    pub committed_bytes: usize,
    pub reserved_bytes: usize,
    pub sound: bool,
}

pub fn check_memory_invariants<T>(writer: &Writer<T>) -> Result<MemoryInvariantReport, AppendVecError> {
    let (committed_chunks, committed_bytes, reserved_bytes) = writer.reservation_snapshot()?;
    let len = writer.len();
    let capacity = writer.capacity();
    let sound = len <= capacity && committed_bytes <= reserved_bytes;
    Ok(MemoryInvariantReport {
        len,
        capacity,
        committed_chunks,
        committed_bytes,
        reserved_bytes,
        sound,
    })
}
