//! `WP-5j` tactic slice `w5j_i42`: TacticStep42.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice42 { pub index: u32 }
impl TacticSlice42 { pub const fn new() -> Self { Self { index: 42 } } }
impl Default for TacticSlice42 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_42_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(42u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i42() {
        assert_eq!(TacticSlice42::new().index, 42);
        assert!(tactic_step_42_cost(2, 1) > tactic_step_42_cost(1, 1));
    }
}
