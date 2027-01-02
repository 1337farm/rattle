//! `WP-5i` refiner slice `w5i_i51`: RefinerRule51.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice51 { pub index: u32 }
impl RefinerSlice51 { pub const fn new() -> Self { Self { index: 51 } } }
impl Default for RefinerSlice51 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_51_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(51u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i51() {
        assert_eq!(RefinerSlice51::new().index, 51);
        assert!(refiner_rule_51_score(1, 2) > refiner_rule_51_score(0, 2));
    }
}
