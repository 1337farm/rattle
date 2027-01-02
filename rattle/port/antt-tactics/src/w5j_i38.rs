//! `WP-5j` tactic slice `w5j_i38`: TacticStep38.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice38 { pub index: u32 }
impl TacticSlice38 { pub const fn new() -> Self { Self { index: 38 } } }
impl Default for TacticSlice38 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn tactic_step_38_cost(goal_depth: u32, branch_count: u32) -> u64 {
    u64::from(goal_depth).saturating_mul(3).saturating_add(u64::from(branch_count)).saturating_add(38u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i38() {
        assert_eq!(TacticSlice38::new().index, 38);
        assert!(tactic_step_38_cost(2, 1) > tactic_step_38_cost(1, 1));
    }
}
