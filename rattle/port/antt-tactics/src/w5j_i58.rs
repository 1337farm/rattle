//! `WP-5j` tactic slice `w5j_i58`: TacticStep58.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice58 { pub index: u32 }
impl TacticSlice58 { pub const fn new() -> Self { Self { index: 58 } } }
impl Default for TacticSlice58 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_58_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(58u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i58() {
        assert_eq!(TacticSlice58::new().index, 58);
        assert!(tactic_step_58_cost(2, 1) > tactic_step_58_cost(1, 1));
    }
}
