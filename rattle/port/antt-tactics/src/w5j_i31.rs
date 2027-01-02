//! `WP-5j` tactic slice `w5j_i31`: TacticStep31.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice31 { pub index: u32 }
impl TacticSlice31 { pub const fn new() -> Self { Self { index: 31 } } }
impl Default for TacticSlice31 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_31_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(31u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i31() {
        assert_eq!(TacticSlice31::new().index, 31);
        assert!(tactic_step_31_cost(2, 1) > tactic_step_31_cost(1, 1));
    }
}
