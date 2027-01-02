//! `WP-6 T2` proved-kernel slice `w6_i35`: Work-meter saturation & remaining budget audit.

use crate::w6_i22::AdviceState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice35 { pub index: u32 }
impl ProvedKernelSlice35 { pub const fn new() -> Self { Self { index: 35 } } }
impl Default for ProvedKernelSlice35 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn remaining_work(state: &AdviceState) -> u64 {
    state.limit.saturating_sub(state.spent)
}

#[must_use]
pub fn can_afford(state: &AdviceState, cost: u64) -> bool {
    state.spent.checked_add(cost).is_some_and(|total| total <= state.limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn work_audit_handles_u64_max_without_wrap() {
        let mut s = AdviceState::default();
        s.spent = u64::MAX - 2;
        s.limit = u64::MAX;
        assert_eq!(remaining_work(&s), 2);
        assert!(can_afford(&s, 2));
        assert!(!can_afford(&s, 3));
    }
}
