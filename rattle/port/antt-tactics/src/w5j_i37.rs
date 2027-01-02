//! `WP-5j` tactic slice `w5j_i37`: TacticStep37.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice37 { pub index: u32 }
impl TacticSlice37 { pub const fn new() -> Self { Self { index: 37 } } }
impl Default for TacticSlice37 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_37_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(37u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i37() {
        assert_eq!(TacticSlice37::new().index, 37);
        assert!(tactic_step_37_cost(2, 1) > tactic_step_37_cost(1, 1));
    }
}
