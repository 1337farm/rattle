//! `WP-5i` refiner slice `w5i_i60`: RefinerRule60.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice60 { pub index: u32 }
impl RefinerSlice60 { pub const fn new() -> Self { Self { index: 60 } } }
impl Default for RefinerSlice60 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_60_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(60u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i60() {
        assert_eq!(RefinerSlice60::new().index, 60);
        assert!(refiner_rule_60_score(1, 2) > refiner_rule_60_score(0, 2));
    }
}
