//! `WP-5j` tactic slice `w5j_i54`: TacticStep54.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice54 { pub index: u32 }
impl TacticSlice54 { pub const fn new() -> Self { Self { index: 54 } } }
impl Default for TacticSlice54 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_54_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(54u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i54() {
        assert_eq!(TacticSlice54::new().index, 54);
        assert!(tactic_step_54_cost(2, 1) > tactic_step_54_cost(1, 1));
    }
}
