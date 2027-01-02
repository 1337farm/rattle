//! `WP-5j` tactic slice `w5j_i29`: TacticStep29.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice29 { pub index: u32 }
impl TacticSlice29 { pub const fn new() -> Self { Self { index: 29 } } }
impl Default for TacticSlice29 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_29_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(29u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i29() {
        assert_eq!(TacticSlice29::new().index, 29);
        assert!(tactic_step_29_cost(2, 1) > tactic_step_29_cost(1, 1));
    }
}
