use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::w1_i02::ObligationScratchArena;
use crate::w1_i04::TrapKind;
use crate::w1_i13::ArenaError;
use crate::w1_i15::{force_epoch, inject_canary_corruption};

pub fn run_unit_trap() -> Result<usize, ArenaError> {
    let mut scratch = ObligationScratchArena::with_capacity(128)?;
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_cb = Arc::clone(&hits);
    scratch.set_trap_hook(Arc::new(move |ev| {
        if matches!(
            ev.kind,
            TrapKind::EpochMismatch | TrapKind::CanaryCorrupted | TrapKind::EpochOverflow
        ) {
            hits_cb.fetch_add(1, Ordering::SeqCst);
        }
    }));

    let h = scratch.alloc(b"trapped")?;
    scratch.reset()?;
    let _ = scratch.resolve(h);

    inject_canary_corruption(&mut scratch, true, 63, 0x00)?;
    let _ = scratch.verify_canaries();

    let mut scratch2 = ObligationScratchArena::with_capacity(64)?;
    let hits_cb2 = Arc::clone(&hits);
    scratch2.set_trap_hook(Arc::new(move |ev| {
        if ev.kind == TrapKind::EpochOverflow {
            hits_cb2.fetch_add(1, Ordering::SeqCst);
        }
    }));
    force_epoch(&mut scratch2, u64::MAX);
    let _ = scratch2.reset();

    if hits.load(Ordering::SeqCst) < 3 {
        return Err(ArenaError::InvalidConfig);
    }
    Ok(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_trap_mechanism() {
        assert_eq!(run_unit_trap().unwrap(), 3);
    }
}
