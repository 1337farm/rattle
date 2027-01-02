//! `WP-5i` refiner slice `w5i_i55`: RefinerRule55.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice55 { pub index: u32 }
impl RefinerSlice55 { pub const fn new() -> Self { Self { index: 55 } } }
impl Default for RefinerSlice55 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_55_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(55u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i55() {
        assert_eq!(RefinerSlice55::new().index, 55);
        assert!(refiner_rule_55_score(1, 2) > refiner_rule_55_score(0, 2));
    }
}
