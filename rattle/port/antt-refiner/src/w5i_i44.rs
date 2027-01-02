//! `WP-5i` refiner slice `w5i_i44`: RefinerRule44.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice44 { pub index: u32 }
impl RefinerSlice44 { pub const fn new() -> Self { Self { index: 44 } } }
impl Default for RefinerSlice44 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_44_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(44u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i44() {
        assert_eq!(RefinerSlice44::new().index, 44);
        assert!(refiner_rule_44_score(1, 2) > refiner_rule_44_score(0, 2));
    }
}
