//! `WP-5j` tactic slice `w5j_i57`: TacticStep57.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice57 { pub index: u32 }
impl TacticSlice57 { pub const fn new() -> Self { Self { index: 57 } } }
impl Default for TacticSlice57 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_57_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(57u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i57() {
        assert_eq!(TacticSlice57::new().index, 57);
        assert!(tactic_step_57_cost(2, 1) > tactic_step_57_cost(1, 1));
    }
}
