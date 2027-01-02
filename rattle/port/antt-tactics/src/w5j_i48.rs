//! `WP-5j` tactic slice `w5j_i48`: TacticStep48.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice48 { pub index: u32 }
impl TacticSlice48 { pub const fn new() -> Self { Self { index: 48 } } }
impl Default for TacticSlice48 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_48_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(48u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i48() {
        assert_eq!(TacticSlice48::new().index, 48);
        assert!(tactic_step_48_cost(2, 1) > tactic_step_48_cost(1, 1));
    }
}
