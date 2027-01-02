//! `WP-5i` refiner slice `w5i_i39`: RefinerRule39.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice39 { pub index: u32 }
impl RefinerSlice39 { pub const fn new() -> Self { Self { index: 39 } } }
impl Default for RefinerSlice39 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_39_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(39u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i39() {
        assert_eq!(RefinerSlice39::new().index, 39);
        assert!(refiner_rule_39_score(1, 2) > refiner_rule_39_score(0, 2));
    }
}
