//! `WP-5i` refiner slice `w5i_i33`: RefinerRule33.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice33 { pub index: u32 }
impl RefinerSlice33 { pub const fn new() -> Self { Self { index: 33 } } }
impl Default for RefinerSlice33 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_33_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(33u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i33() {
        assert_eq!(RefinerSlice33::new().index, 33);
        assert!(refiner_rule_33_score(1, 2) > refiner_rule_33_score(0, 2));
    }
}
