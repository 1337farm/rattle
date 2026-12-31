//! W3-I03: Cache-line-padded atomic publication counter (`Published`).

use std::sync::atomic::{AtomicUsize, Ordering};

/// Cache-line-aligned atomic length counter mediating release/acquire publication
/// between the single writer and concurrent wait-free readers.
#[derive(Debug)]
#[repr(align(128))]
pub struct Published(AtomicUsize);

impl Published {
    pub const fn new(initial: usize) -> Self {
        Self(AtomicUsize::new(initial))
    }

    #[inline]
    pub fn load_acquire(&self) -> usize {
        self.0.load(Ordering::Acquire)
    }

    #[inline]
    pub fn load_relaxed(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    #[inline]
    pub fn store_release(&self, new_len: usize) {
        self.0.store(new_len, Ordering::Release);
    }

    #[inline]
    pub fn compare_exchange_release(
        &self,
        current: usize,
        new: usize,
    ) -> Result<usize, usize> {
        self.0
            .compare_exchange(current, new, Ordering::Release, Ordering::Acquire)
    }
}
