//! `WP-5j` tactic slice `w5j_i53`: TacticStep53.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice53 { pub index: u32 }
impl TacticSlice53 { pub const fn new() -> Self { Self { index: 53 } } }
impl Default for TacticSlice53 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_53_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(53u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i53() {
        assert_eq!(TacticSlice53::new().index, 53);
        assert!(tactic_step_53_cost(2, 1) > tactic_step_53_cost(1, 1));
    }
}
