//! `WP-5i` refiner slice `w5i_i07`: IsFlex.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice07 { pub index: u32 }
impl RefinerSlice07 { pub const fn new() -> Self { Self { index: 7 } } }
impl Default for RefinerSlice07 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_flex_head(t: &crate::w5i_i01::Term) -> bool {
    match t { crate::w5i_i01::Term::Meta(_) => true, crate::w5i_i01::Term::App(f, _) => is_flex_head(f), _ => false }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i07() {
        assert_eq!(RefinerSlice07::new().index, 7);
        assert!(is_flex_head(&crate::w5i_i01::Term::Meta(2))); assert!(!is_flex_head(&crate::w5i_i01::Term::Var(0)));
    }
}
