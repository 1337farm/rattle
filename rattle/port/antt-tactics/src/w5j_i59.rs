//! `WP-5j` tactic slice `w5j_i59`: TacticStep59.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice59 { pub index: u32 }
impl TacticSlice59 { pub const fn new() -> Self { Self { index: 59 } } }
impl Default for TacticSlice59 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_59_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(59u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i59() {
        assert_eq!(TacticSlice59::new().index, 59);
        assert!(tactic_step_59_cost(2, 1) > tactic_step_59_cost(1, 1));
    }
}
