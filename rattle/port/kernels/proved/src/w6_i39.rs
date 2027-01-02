//! `WP-6 T2` proved-kernel slice `w6_i39`: Monotonic stage barrier for memo table invalidation.

use crate::w6_i21::MemoTable;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice39 { pub index: u32 }
impl ProvedKernelSlice39 { pub const fn new() -> Self { Self { index: 39 } } }
impl Default for ProvedKernelSlice39 { fn default() -> Self { Self::new() } }

/// Advance `memo` strictly monotonically; returns `false` if `next_stage <= current_stage`.
pub fn advance_stage_strict(memo: &mut MemoTable, current_stage: &mut u32, next_stage: u32) -> bool {
    if next_stage <= *current_stage {
        return false;
    }
    *current_stage = next_stage;
    memo.set_stage(next_stage);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_stage_barrier_clears_memo_on_advance() {
        let mut memo = MemoTable::default();
        memo.check.insert(1, true);
        let mut stage = 0u32;
        assert!(!advance_stage_strict(&mut memo, &mut stage, 0));
        assert!(advance_stage_strict(&mut memo, &mut stage, 1));
        assert!(memo.check.is_empty());
    }
}
