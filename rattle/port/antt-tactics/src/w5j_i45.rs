//! `WP-5j` tactic slice `w5j_i45`: TacticStep45.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice45 { pub index: u32 }
impl TacticSlice45 { pub const fn new() -> Self { Self { index: 45 } } }
impl Default for TacticSlice45 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_45_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(45u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i45() {
        assert_eq!(TacticSlice45::new().index, 45);
        assert!(tactic_step_45_cost(2, 1) > tactic_step_45_cost(1, 1));
    }
}
