use std::sync::atomic::{AtomicUsize, Ordering};

use crate::w1_i13::ArenaError;

/// Cache-line-aligned publication counter mirroring `antt-appendvec/src/lib.rs:39-40`.
#[repr(align(128))]
#[derive(Debug)]
pub struct Published(AtomicUsize);

impl Published {
    #[inline]
    pub const fn new(initial: usize) -> Self {
        Self(AtomicUsize::new(initial))
    }

    #[inline]
    pub fn load_acquire(&self) -> usize {
        self.0.load(Ordering::Acquire)
    }

    /// Monotonically publishes `new_len` using Release ordering.
    /// Rejects non-monotonic regressions (`new_len < current`).
    #[inline]
    pub fn store_release(&self, new_len: usize) -> Result<(), ArenaError> {
        let current = self.0.load(Ordering::Acquire);
        if new_len < current {
            return Err(ArenaError::MonotonicityViolation {
                previous: current,
                attempted: new_len,
            });
        }
        self.0.store(new_len, Ordering::Release);
        Ok(())
    }
}
