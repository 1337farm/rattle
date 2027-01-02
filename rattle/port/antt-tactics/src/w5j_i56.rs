//! `WP-5j` tactic slice `w5j_i56`: TacticStep56.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice56 { pub index: u32 }
impl TacticSlice56 { pub const fn new() -> Self { Self { index: 56 } } }
impl Default for TacticSlice56 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_56_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(56u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i56() {
        assert_eq!(TacticSlice56::new().index, 56);
        assert!(tactic_step_56_cost(2, 1) > tactic_step_56_cost(1, 1));
    }
}
