//! `WP-5i` refiner slice `w5i_i35`: RefinerRule35.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice35 { pub index: u32 }
impl RefinerSlice35 { pub const fn new() -> Self { Self { index: 35 } } }
impl Default for RefinerSlice35 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_35_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(35u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i35() {
        assert_eq!(RefinerSlice35::new().index, 35);
        assert!(refiner_rule_35_score(1, 2) > refiner_rule_35_score(0, 2));
    }
}
