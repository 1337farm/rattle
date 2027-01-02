//! `WP-5i` refiner slice `w5i_i54`: RefinerRule54.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice54 { pub index: u32 }
impl RefinerSlice54 { pub const fn new() -> Self { Self { index: 54 } } }
impl Default for RefinerSlice54 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_54_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(54u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i54() {
        assert_eq!(RefinerSlice54::new().index, 54);
        assert!(refiner_rule_54_score(1, 2) > refiner_rule_54_score(0, 2));
    }
}
