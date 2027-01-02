//! `WP-5j` tactic slice `w5j_i28`: TacticStep28.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice28 { pub index: u32 }
impl TacticSlice28 { pub const fn new() -> Self { Self { index: 28 } } }
impl Default for TacticSlice28 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_28_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(28u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i28() {
        assert_eq!(TacticSlice28::new().index, 28);
        assert!(tactic_step_28_cost(2, 1) > tactic_step_28_cost(1, 1));
    }
}
