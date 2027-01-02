//! `WP-5i` refiner slice `w5i_i46`: RefinerRule46.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice46 { pub index: u32 }
impl RefinerSlice46 { pub const fn new() -> Self { Self { index: 46 } } }
impl Default for RefinerSlice46 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_46_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(46u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i46() {
        assert_eq!(RefinerSlice46::new().index, 46);
        assert!(refiner_rule_46_score(1, 2) > refiner_rule_46_score(0, 2));
    }
}
