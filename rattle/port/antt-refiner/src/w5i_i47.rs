//! `WP-5i` refiner slice `w5i_i47`: RefinerRule47.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice47 { pub index: u32 }
impl RefinerSlice47 { pub const fn new() -> Self { Self { index: 47 } } }
impl Default for RefinerSlice47 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_47_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(47u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i47() {
        assert_eq!(RefinerSlice47::new().index, 47);
        assert!(refiner_rule_47_score(1, 2) > refiner_rule_47_score(0, 2));
    }
}
