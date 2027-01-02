//! `WP-5j` tactic slice `w5j_i34`: TacticStep34.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice34 { pub index: u32 }
impl TacticSlice34 { pub const fn new() -> Self { Self { index: 34 } } }
impl Default for TacticSlice34 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_34_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(34u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i34() {
        assert_eq!(TacticSlice34::new().index, 34);
        assert!(tactic_step_34_cost(2, 1) > tactic_step_34_cost(1, 1));
    }
}
