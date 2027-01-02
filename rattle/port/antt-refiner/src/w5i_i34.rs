//! `WP-5i` refiner slice `w5i_i34`: RefinerRule34.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice34 { pub index: u32 }
impl RefinerSlice34 { pub const fn new() -> Self { Self { index: 34 } } }
impl Default for RefinerSlice34 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_34_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(34u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i34() {
        assert_eq!(RefinerSlice34::new().index, 34);
        assert!(refiner_rule_34_score(1, 2) > refiner_rule_34_score(0, 2));
    }
}
