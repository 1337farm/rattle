//! `WP-5i` refiner slice `w5i_i38`: RefinerRule38.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice38 { pub index: u32 }
impl RefinerSlice38 { pub const fn new() -> Self { Self { index: 38 } } }
impl Default for RefinerSlice38 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn refiner_rule_38_score(priority: u32, depth: u32) -> u64 {
    (u64::from(priority) << 16).saturating_add(u64::from(depth)).saturating_add(38u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i38() {
        assert_eq!(RefinerSlice38::new().index, 38);
        assert!(refiner_rule_38_score(1, 2) > refiner_rule_38_score(0, 2));
    }
}
