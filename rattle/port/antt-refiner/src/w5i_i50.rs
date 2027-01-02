//! `WP-5i` refiner slice `w5i_i50`: RefinerRule50.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice50 { pub index: u32 }
impl RefinerSlice50 { pub const fn new() -> Self { Self { index: 50 } } }
impl Default for RefinerSlice50 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_50_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(50u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i50() {
        assert_eq!(RefinerSlice50::new().index, 50);
        assert!(refiner_rule_50_score(1, 2) > refiner_rule_50_score(0, 2));
    }
}
