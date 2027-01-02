//! `WP-5i` refiner slice `w5i_i37`: RefinerRule37.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice37 { pub index: u32 }
impl RefinerSlice37 { pub const fn new() -> Self { Self { index: 37 } } }
impl Default for RefinerSlice37 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_37_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(37u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i37() {
        assert_eq!(RefinerSlice37::new().index, 37);
        assert!(refiner_rule_37_score(1, 2) > refiner_rule_37_score(0, 2));
    }
}
