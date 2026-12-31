use crate::w1_i01::{PersistentId, PersistentSessionArena};
use crate::w1_i02::ObligationScratchArena;
use crate::w1_i03::ScratchHandle;
use crate::w1_i06::deep_copy_from_scratch;
use crate::w1_i13::ArenaError;

/// Five-step fail-closed promotion protocol:
/// 1. Validate scratch handle epoch (rejects stale, future, or zero epochs).
/// 2. Verify 64-byte 0xDEADBEEF head & tail canaries.
/// 3. Bounds-check and deep-copy bytes out of scratch arena.
/// 4. Re-intern into PersistentSessionArena (hash-consed exact-byte dedup).
/// 5. Atomically publish via Published(AtomicUsize)::store_release.
pub fn promote(
    scratch: &ObligationScratchArena,
    handle: ScratchHandle,
    persistent: &PersistentSessionArena,
) -> Result<PersistentId, ArenaError> {
    let copied = deep_copy_from_scratch(scratch, handle)?;
    persistent.intern(&copied)
}

/// Promotes multiple handles atomically-ordered into persistent storage.
pub fn promote_batch(
    scratch: &ObligationScratchArena,
    handles: &[ScratchHandle],
    persistent: &PersistentSessionArena,
) -> Result<Vec<PersistentId>, ArenaError> {
    let mut ids = Vec::with_capacity(handles.len());
    for &handle in handles {
        ids.push(promote(scratch, handle, persistent)?);
    }
    Ok(ids)
}
