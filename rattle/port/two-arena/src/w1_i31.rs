use crate::w1_i02::ObligationScratchArena;
use crate::w1_i03::ScratchHandle;
use crate::w1_i13::ArenaError;

/// Variant edge cases: 0-byte allocations, alignment at unaligned cursor, and forged OOB handles.
pub fn run_variant_edge_cases() -> Result<usize, ArenaError> {
    let mut scratch = ObligationScratchArena::with_capacity(64)?;
    let empty_h = scratch.alloc(b"")?;
    if !empty_h.is_empty() || scratch.resolve(empty_h)? != b"" {
        return Err(ArenaError::InvalidConfig);
    }
    let _b = scratch.alloc(b"x")?;
    let aligned_empty = scratch.alloc_aligned(b"", 64)?;
    if aligned_empty.offset() != 64 || scratch.resolve(aligned_empty)? != b"" {
        return Err(ArenaError::InvalidConfig);
    }
    // Forged handle with u32::MAX offset + len overflow
    let forged = ScratchHandle::new(scratch.epoch(), u32::MAX, 16);
    if scratch.resolve(forged).is_ok() {
        return Err(ArenaError::InvalidConfig);
    }
    scratch.verify_canaries()?;
    Ok(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_edge_cases() {
        assert_eq!(run_variant_edge_cases().unwrap(), 4);
    }
}
