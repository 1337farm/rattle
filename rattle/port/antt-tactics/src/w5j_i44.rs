//! `WP-5j` tactic slice `w5j_i44`: TacticStep44.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice44 { pub index: u32 }
impl TacticSlice44 { pub const fn new() -> Self { Self { index: 44 } } }
impl Default for TacticSlice44 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_44_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(44u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i44() {
        assert_eq!(TacticSlice44::new().index, 44);
        assert!(tactic_step_44_cost(2, 1) > tactic_step_44_cost(1, 1));
    }
}
