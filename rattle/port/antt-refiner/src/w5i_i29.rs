//! `WP-5i` refiner slice `w5i_i29`: LevelTrivial.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice29 { pub index: u32 }
impl RefinerSlice29 { pub const fn new() -> Self { Self { index: 29 } } }
impl Default for RefinerSlice29 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_trivial_level_eq(eq: &crate::w5i_i02::LevelEq) -> bool {
    eq.lhs == eq.rhs && eq.delta == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i29() {
        assert_eq!(RefinerSlice29::new().index, 29);
        assert!(is_trivial_level_eq(&crate::w5i_i02::LevelEq { lhs: 0, rhs: 0, delta: 0 }));
    }
}
