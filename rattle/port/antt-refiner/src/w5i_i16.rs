//! `WP-5i` refiner slice `w5i_i16`: ScopeCheck.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice16 { pub index: u32 }
impl RefinerSlice16 { pub const fn new() -> Self { Self { index: 16 } } }
impl Default for RefinerSlice16 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn all_vars_in_scope(t: &crate::w5i_i01::Term, depth: u32) -> bool {
    crate::w5i_i12::collect_vars(t).into_iter().all(|v| v < depth)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i16() {
        assert_eq!(RefinerSlice16::new().index, 16);
        assert!(all_vars_in_scope(&crate::w5i_i01::Term::Var(2), 3)); assert!(!all_vars_in_scope(&crate::w5i_i01::Term::Var(3), 3));
    }
}
