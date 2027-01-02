//! `WP-5i` refiner slice `w5i_i45`: RefinerRule45.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice45 { pub index: u32 }
impl RefinerSlice45 { pub const fn new() -> Self { Self { index: 45 } } }
impl Default for RefinerSlice45 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_45_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(45u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i45() {
        assert_eq!(RefinerSlice45::new().index, 45);
        assert!(refiner_rule_45_score(1, 2) > refiner_rule_45_score(0, 2));
    }
}
