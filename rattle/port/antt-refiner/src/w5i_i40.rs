//! `WP-5i` refiner slice `w5i_i40`: RefinerRule40.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice40 { pub index: u32 }
impl RefinerSlice40 { pub const fn new() -> Self { Self { index: 40 } } }
impl Default for RefinerSlice40 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_40_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(40u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i40() {
        assert_eq!(RefinerSlice40::new().index, 40);
        assert!(refiner_rule_40_score(1, 2) > refiner_rule_40_score(0, 2));
    }
}
