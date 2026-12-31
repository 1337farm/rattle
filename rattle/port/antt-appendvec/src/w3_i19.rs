//! W3-I19: Migration compatibility bridge from upstream mmap-based `antt-appendvec`.
use crate::w3_i01::{AppendVec, AppendVecError};
use crate::w3_i04::DEFAULT_CHUNK_BUDGET_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationProfile {
    pub chunk_len: usize,
    pub max_chunks: usize,
    pub uses_mmap: bool,
    pub uses_sha_ni_asm: bool,
}

pub fn default_migration_profile<T>() -> MigrationProfile {
    let elem = std::mem::size_of::<T>().max(1);
    let chunk_len = (DEFAULT_CHUNK_BUDGET_BYTES / elem).clamp(64, 65_536);
    MigrationProfile {
        chunk_len,
        max_chunks: 1024,
        uses_mmap: false,
        uses_sha_ni_asm: false,
    }
}

pub fn open_migrated<T>(profile: MigrationProfile) -> Result<AppendVec<T>, AppendVecError> {
    AppendVec::new(profile.chunk_len, profile.max_chunks)
}
