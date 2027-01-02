//! `WP-5j` tactic slice `w5j_i27`: TacticStep27.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice27 { pub index: u32 }
impl TacticSlice27 { pub const fn new() -> Self { Self { index: 27 } } }
impl Default for TacticSlice27 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_27_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(27u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i27() {
        assert_eq!(TacticSlice27::new().index, 27);
        assert!(tactic_step_27_cost(2, 1) > tactic_step_27_cost(1, 1));
    }
}
