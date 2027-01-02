//! `WP-5i` refiner slice `w5i_i41`: RefinerRule41.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice41 { pub index: u32 }
impl RefinerSlice41 { pub const fn new() -> Self { Self { index: 41 } } }
impl Default for RefinerSlice41 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_41_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(41u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i41() {
        assert_eq!(RefinerSlice41::new().index, 41);
        assert!(refiner_rule_41_score(1, 2) > refiner_rule_41_score(0, 2));
    }
}
