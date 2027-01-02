//! `WP-5j` tactic slice `w5j_i47`: TacticStep47.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice47 { pub index: u32 }
impl TacticSlice47 { pub const fn new() -> Self { Self { index: 47 } } }
impl Default for TacticSlice47 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_47_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(47u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i47() {
        assert_eq!(TacticSlice47::new().index, 47);
        assert!(tactic_step_47_cost(2, 1) > tactic_step_47_cost(1, 1));
    }
}
