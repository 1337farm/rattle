//! `WP-5j` tactic slice `w5j_i24`: TacticStep24.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice24 { pub index: u32 }
impl TacticSlice24 { pub const fn new() -> Self { Self { index: 24 } } }
impl Default for TacticSlice24 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_24_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(24u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i24() {
        assert_eq!(TacticSlice24::new().index, 24);
        assert!(tactic_step_24_cost(2, 1) > tactic_step_24_cost(1, 1));
    }
}
