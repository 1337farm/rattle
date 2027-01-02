//! `WP-5i` refiner slice `w5i_i53`: RefinerRule53.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice53 { pub index: u32 }
impl RefinerSlice53 { pub const fn new() -> Self { Self { index: 53 } } }
impl Default for RefinerSlice53 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_53_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(53u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i53() {
        assert_eq!(RefinerSlice53::new().index, 53);
        assert!(refiner_rule_53_score(1, 2) > refiner_rule_53_score(0, 2));
    }
}
