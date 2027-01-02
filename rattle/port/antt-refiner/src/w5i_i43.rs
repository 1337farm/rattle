//! `WP-5i` refiner slice `w5i_i43`: RefinerRule43.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice43 { pub index: u32 }
impl RefinerSlice43 { pub const fn new() -> Self { Self { index: 43 } } }
impl Default for RefinerSlice43 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_43_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(43u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i43() {
        assert_eq!(RefinerSlice43::new().index, 43);
        assert!(refiner_rule_43_score(1, 2) > refiner_rule_43_score(0, 2));
    }
}
