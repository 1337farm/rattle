//! `WP-5i` refiner slice `w5i_i56`: RefinerRule56.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice56 { pub index: u32 }
impl RefinerSlice56 { pub const fn new() -> Self { Self { index: 56 } } }
impl Default for RefinerSlice56 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_56_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(56u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i56() {
        assert_eq!(RefinerSlice56::new().index, 56);
        assert!(refiner_rule_56_score(1, 2) > refiner_rule_56_score(0, 2));
    }
}
