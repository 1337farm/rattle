//! `WP-5j` tactic slice `w5j_i51`: TacticStep51.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice51 { pub index: u32 }
impl TacticSlice51 { pub const fn new() -> Self { Self { index: 51 } } }
impl Default for TacticSlice51 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_51_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(51u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i51() {
        assert_eq!(TacticSlice51::new().index, 51);
        assert!(tactic_step_51_cost(2, 1) > tactic_step_51_cost(1, 1));
    }
}
