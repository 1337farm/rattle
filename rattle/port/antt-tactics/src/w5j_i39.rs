//! `WP-5j` tactic slice `w5j_i39`: TacticStep39.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice39 { pub index: u32 }
impl TacticSlice39 { pub const fn new() -> Self { Self { index: 39 } } }
impl Default for TacticSlice39 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_39_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(39u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i39() {
        assert_eq!(TacticSlice39::new().index, 39);
        assert!(tactic_step_39_cost(2, 1) > tactic_step_39_cost(1, 1));
    }
}
