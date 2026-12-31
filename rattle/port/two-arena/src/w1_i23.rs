use crate::w1_i02::ObligationScratchArena;
use crate::w1_i03::ScratchHandle;
use crate::w1_i13::ArenaError;
use crate::w1_i15::force_epoch;

pub fn run_unit_epoch() -> Result<usize, ArenaError> {
    let mut scratch = ObligationScratchArena::with_capacity(256)?;
    let h1 = scratch.alloc(b"ep1")?;
    let next = scratch.reset()?;
    if next != 2 || scratch.resolve(h1).is_ok() {
        return Err(ArenaError::InvalidConfig);
    }
    // Reject future epoch and zero epoch forgery
    let future = ScratchHandle::new(99, 0, 0);
    let zero = ScratchHandle::new(0, 0, 0);
    if scratch.resolve(future).is_ok() || scratch.resolve(zero).is_ok() {
        return Err(ArenaError::InvalidConfig);
    }
    // u64::MAX checked_add(1) must return EpochOverflow and poison without wrapping
    force_epoch(&mut scratch, u64::MAX);
    match scratch.reset() {
        Err(ArenaError::EpochOverflow) => {}
        _ => return Err(ArenaError::InvalidConfig),
    }
    if scratch.epoch() != u64::MAX || !scratch.is_poisoned() || scratch.alloc(b"x").is_ok() {
        return Err(ArenaError::InvalidConfig);
    }
    Ok(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_epoch_mechanism() {
        assert_eq!(run_unit_epoch().unwrap(), 4);
    }
}
