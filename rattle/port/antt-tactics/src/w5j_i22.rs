//! `WP-5j` tactic slice `w5j_i22`: TacticStep22.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice22 { pub index: u32 }
impl TacticSlice22 { pub const fn new() -> Self { Self { index: 22 } } }
impl Default for TacticSlice22 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_22_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(22u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i22() {
        assert_eq!(TacticSlice22::new().index, 22);
        assert!(tactic_step_22_cost(2, 1) > tactic_step_22_cost(1, 1));
    }
}
