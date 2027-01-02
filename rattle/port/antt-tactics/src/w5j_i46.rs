//! `WP-5j` tactic slice `w5j_i46`: TacticStep46.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice46 { pub index: u32 }
impl TacticSlice46 { pub const fn new() -> Self { Self { index: 46 } } }
impl Default for TacticSlice46 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_46_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(46u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i46() {
        assert_eq!(TacticSlice46::new().index, 46);
        assert!(tactic_step_46_cost(2, 1) > tactic_step_46_cost(1, 1));
    }
}
