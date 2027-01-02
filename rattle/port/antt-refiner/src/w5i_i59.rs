//! `WP-5i` refiner slice `w5i_i59`: RefinerRule59.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice59 { pub index: u32 }
impl RefinerSlice59 { pub const fn new() -> Self { Self { index: 59 } } }
impl Default for RefinerSlice59 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_59_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(59u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i59() {
        assert_eq!(RefinerSlice59::new().index, 59);
        assert!(refiner_rule_59_score(1, 2) > refiner_rule_59_score(0, 2));
    }
}
