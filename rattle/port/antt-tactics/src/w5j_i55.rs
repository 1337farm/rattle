//! `WP-5j` tactic slice `w5j_i55`: TacticStep55.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice55 { pub index: u32 }
impl TacticSlice55 { pub const fn new() -> Self { Self { index: 55 } } }
impl Default for TacticSlice55 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_55_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(55u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i55() {
        assert_eq!(TacticSlice55::new().index, 55);
        assert!(tactic_step_55_cost(2, 1) > tactic_step_55_cost(1, 1));
    }
}
