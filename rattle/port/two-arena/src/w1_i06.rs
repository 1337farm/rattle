use crate::w1_i02::ObligationScratchArena;
use crate::w1_i03::ScratchHandle;
use crate::w1_i13::ArenaError;

/// Deep-copies validated bytes out of an ObligationScratchArena so the promoted
/// payload holds zero lifetime or memory alias to the scratch buffer.
pub fn deep_copy_from_scratch(
    scratch: &ObligationScratchArena,
    handle: ScratchHandle,
) -> Result<Vec<u8>, ArenaError> {
    let slice = scratch.resolve(handle)?;
    Ok(slice.to_vec())
}

/// Copies into a caller-provided reusable buffer to avoid per-call allocations.
pub fn deep_copy_into(
    scratch: &ObligationScratchArena,
    handle: ScratchHandle,
    dst: &mut Vec<u8>,
) -> Result<usize, ArenaError> {
    let slice = scratch.resolve(handle)?;
    dst.clear();
    dst.extend_from_slice(slice);
    Ok(slice.len())
}
