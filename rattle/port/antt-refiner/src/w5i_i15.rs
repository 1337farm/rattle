//! `WP-5i` refiner slice `w5i_i15`: IsClosedMeta.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice15 { pub index: u32 }
impl RefinerSlice15 { pub const fn new() -> Self { Self { index: 15 } } }
impl Default for RefinerSlice15 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_meta_free(t: &crate::w5i_i01::Term) -> bool {
    crate::w5i_i11::collect_metas(t).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i15() {
        assert_eq!(RefinerSlice15::new().index, 15);
        assert!(is_meta_free(&crate::w5i_i01::Term::Var(0))); assert!(!is_meta_free(&crate::w5i_i01::Term::Meta(0)));
    }
}
