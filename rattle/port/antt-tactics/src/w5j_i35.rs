//! `WP-5j` tactic slice `w5j_i35`: TacticStep35.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice35 { pub index: u32 }
impl TacticSlice35 { pub const fn new() -> Self { Self { index: 35 } } }
impl Default for TacticSlice35 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_35_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(35u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i35() {
        assert_eq!(TacticSlice35::new().index, 35);
        assert!(tactic_step_35_cost(2, 1) > tactic_step_35_cost(1, 1));
    }
}
