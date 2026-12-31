use crate::w1_i02::ObligationScratchArena;
use crate::w1_i03::ScratchHandle;
use crate::w1_i13::ArenaError;

pub fn run_property_epoch_safety() -> Result<usize, ArenaError> {
    let mut scratch = ObligationScratchArena::with_capacity(512)?;
    let mut stale_handles: Vec<ScratchHandle> = Vec::with_capacity(100);

    for step in 0u32..100 {
        let payload = format!("obligation_{step}");
        let h = scratch.alloc(payload.as_bytes())?;
        if scratch.resolve(h)? != payload.as_bytes() {
            return Err(ArenaError::InvalidConfig);
        }
        for &old in &stale_handles {
            if scratch.resolve(old).is_ok() {
                return Err(ArenaError::InvalidConfig);
            }
        }
        stale_handles.push(h);
        scratch.reset()?;
    }
    Ok(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_epoch_safety() {
        assert_eq!(run_property_epoch_safety().unwrap(), 100);
    }
}
