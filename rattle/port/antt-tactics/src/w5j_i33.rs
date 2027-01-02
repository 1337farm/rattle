//! `WP-5j` tactic slice `w5j_i33`: TacticStep33.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice33 { pub index: u32 }
impl TacticSlice33 { pub const fn new() -> Self { Self { index: 33 } } }
impl Default for TacticSlice33 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_33_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(33u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i33() {
        assert_eq!(TacticSlice33::new().index, 33);
        assert!(tactic_step_33_cost(2, 1) > tactic_step_33_cost(1, 1));
    }
}
