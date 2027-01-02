//! `WP-6 T2` proved-kernel slice `w6_i30`: Bounded gift-replay guard.

use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice30 { pub index: u32 }
impl ProvedKernelSlice30 { pub const fn new() -> Self { Self { index: 30 } } }
impl Default for ProvedKernelSlice30 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftReplayGuard {
    seen: BTreeSet<(u32, u64)>,
    cap: usize,
}

impl GiftReplayGuard {
    #[must_use]
    pub fn new(cap: usize) -> Self { Self { seen: BTreeSet::new(), cap } }
    /// Fail closed if `(item_id, digest)` was already seen or capacity is exhausted.
    pub fn admit(&mut self, item_id: u32, digest: u64) -> bool {
        if self.seen.contains(&(item_id, digest)) || self.seen.len() >= self.cap {
            return false;
        }
        self.seen.insert((item_id, digest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gift_replay_guard_rejects_duplicates_and_full() {
        let mut g = GiftReplayGuard::new(2);
        assert!(g.admit(1, 10));
        assert!(!g.admit(1, 10));
        assert!(g.admit(2, 20));
        assert!(!g.admit(3, 30));
    }
}
