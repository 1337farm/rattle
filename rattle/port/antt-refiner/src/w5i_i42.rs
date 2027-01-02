//! `WP-5i` refiner slice `w5i_i42`: RefinerRule42.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice42 { pub index: u32 }
impl RefinerSlice42 { pub const fn new() -> Self { Self { index: 42 } } }
impl Default for RefinerSlice42 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_42_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(42u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i42() {
        assert_eq!(RefinerSlice42::new().index, 42);
        assert!(refiner_rule_42_score(1, 2) > refiner_rule_42_score(0, 2));
    }
}
