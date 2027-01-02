//! `WP-5j` tactic slice `w5j_i21`: TacticStep21.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice21 { pub index: u32 }
impl TacticSlice21 { pub const fn new() -> Self { Self { index: 21 } } }
impl Default for TacticSlice21 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_21_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(21u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i21() {
        assert_eq!(TacticSlice21::new().index, 21);
        assert!(tactic_step_21_cost(2, 1) > tactic_step_21_cost(1, 1));
    }
}
