//! `WP-5j` tactic slice `w5j_i32`: TacticStep32.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice32 { pub index: u32 }
impl TacticSlice32 { pub const fn new() -> Self { Self { index: 32 } } }
impl Default for TacticSlice32 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_32_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(32u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i32() {
        assert_eq!(TacticSlice32::new().index, 32);
        assert!(tactic_step_32_cost(2, 1) > tactic_step_32_cost(1, 1));
    }
}
