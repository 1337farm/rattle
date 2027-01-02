//! `WP-5j` tactic slice `w5j_i41`: TacticStep41.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice41 { pub index: u32 }
impl TacticSlice41 { pub const fn new() -> Self { Self { index: 41 } } }
impl Default for TacticSlice41 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_41_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(41u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i41() {
        assert_eq!(TacticSlice41::new().index, 41);
        assert!(tactic_step_41_cost(2, 1) > tactic_step_41_cost(1, 1));
    }
}
