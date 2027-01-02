//! `WP-5j` tactic slice `w5j_i52`: TacticStep52.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice52 { pub index: u32 }
impl TacticSlice52 { pub const fn new() -> Self { Self { index: 52 } } }
impl Default for TacticSlice52 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_52_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(52u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i52() {
        assert_eq!(TacticSlice52::new().index, 52);
        assert!(tactic_step_52_cost(2, 1) > tactic_step_52_cost(1, 1));
    }
}
