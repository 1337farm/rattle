//! `WP-5i` refiner slice `w5i_i48`: RefinerRule48.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice48 { pub index: u32 }
impl RefinerSlice48 { pub const fn new() -> Self { Self { index: 48 } } }
impl Default for RefinerSlice48 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_48_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(48u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i48() {
        assert_eq!(RefinerSlice48::new().index, 48);
        assert!(refiner_rule_48_score(1, 2) > refiner_rule_48_score(0, 2));
    }
}
