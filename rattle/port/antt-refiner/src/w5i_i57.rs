//! `WP-5i` refiner slice `w5i_i57`: RefinerRule57.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice57 { pub index: u32 }
impl RefinerSlice57 { pub const fn new() -> Self { Self { index: 57 } } }
impl Default for RefinerSlice57 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_57_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(57u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i57() {
        assert_eq!(RefinerSlice57::new().index, 57);
        assert!(refiner_rule_57_score(1, 2) > refiner_rule_57_score(0, 2));
    }
}
