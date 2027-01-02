//! `WP-5j` tactic slice `w5j_i50`: TacticStep50.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice50 { pub index: u32 }
impl TacticSlice50 { pub const fn new() -> Self { Self { index: 50 } } }
impl Default for TacticSlice50 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_50_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(50u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i50() {
        assert_eq!(TacticSlice50::new().index, 50);
        assert!(tactic_step_50_cost(2, 1) > tactic_step_50_cost(1, 1));
    }
}
