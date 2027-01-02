//! `WP-5j` tactic slice `w5j_i25`: TacticStep25.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice25 { pub index: u32 }
impl TacticSlice25 { pub const fn new() -> Self { Self { index: 25 } } }
impl Default for TacticSlice25 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_25_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(25u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i25() {
        assert_eq!(TacticSlice25::new().index, 25);
        assert!(tactic_step_25_cost(2, 1) > tactic_step_25_cost(1, 1));
    }
}
