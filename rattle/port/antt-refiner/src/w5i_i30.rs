//! `WP-5i` refiner slice `w5i_i30`: LevelCycle.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice30 { pub index: u32 }
impl RefinerSlice30 { pub const fn new() -> Self { Self { index: 30 } } }
impl Default for RefinerSlice30 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_self_positive_delta(eq: &crate::w5i_i02::LevelEq) -> bool {
    eq.lhs == eq.rhs && eq.delta > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i30() {
        assert_eq!(RefinerSlice30::new().index, 30);
        assert!(is_self_positive_delta(&crate::w5i_i02::LevelEq { lhs: 1, rhs: 1, delta: 1 }));
    }
}
