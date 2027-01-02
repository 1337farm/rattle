//! `WP-5i` refiner slice `w5i_i36`: RefinerRule36.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice36 { pub index: u32 }
impl RefinerSlice36 { pub const fn new() -> Self { Self { index: 36 } } }
impl Default for RefinerSlice36 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_36_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(36u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i36() {
        assert_eq!(RefinerSlice36::new().index, 36);
        assert!(refiner_rule_36_score(1, 2) > refiner_rule_36_score(0, 2));
    }
}
