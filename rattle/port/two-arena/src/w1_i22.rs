use crate::w1_i02::ObligationScratchArena;
use crate::w1_i13::ArenaError;

pub fn run_unit_scratch() -> Result<usize, ArenaError> {
    let mut scratch = ObligationScratchArena::with_capacity(512)?;
    let h1 = scratch.alloc_aligned(b"a", 1)?;
    let h2 = scratch.alloc_aligned(b"12345678", 8)?;
    let h3 = scratch.alloc_aligned(b"block", 64)?;
    if (h2.offset() % 8) != 0 || (h3.offset() % 64) != 0 {
        return Err(ArenaError::InvalidAlignment { align: 64 });
    }
    if scratch.resolve(h1)? != b"a" || scratch.resolve(h2)? != b"12345678" || scratch.resolve(h3)? != b"block" {
        return Err(ArenaError::InvalidConfig);
    }
    if scratch.alloc_aligned(b"x", 0).is_ok() || scratch.alloc_aligned(b"x", 3).is_ok() {
        return Err(ArenaError::InvalidAlignment { align: 3 });
    }
    scratch.verify_canaries()?;
    Ok(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_obligation_scratch_arena() {
        assert_eq!(run_unit_scratch().unwrap(), 4);
    }
}
