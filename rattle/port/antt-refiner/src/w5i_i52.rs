//! `WP-5i` refiner slice `w5i_i52`: RefinerRule52.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice52 { pub index: u32 }
impl RefinerSlice52 { pub const fn new() -> Self { Self { index: 52 } } }
impl Default for RefinerSlice52 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_52_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(52u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i52() {
        assert_eq!(RefinerSlice52::new().index, 52);
        assert!(refiner_rule_52_score(1, 2) > refiner_rule_52_score(0, 2));
    }
}
