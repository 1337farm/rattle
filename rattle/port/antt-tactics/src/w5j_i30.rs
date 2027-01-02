//! `WP-5j` tactic slice `w5j_i30`: TacticStep30.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice30 { pub index: u32 }
impl TacticSlice30 { pub const fn new() -> Self { Self { index: 30 } } }
impl Default for TacticSlice30 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_30_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(30u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i30() {
        assert_eq!(TacticSlice30::new().index, 30);
        assert!(tactic_step_30_cost(2, 1) > tactic_step_30_cost(1, 1));
    }
}
