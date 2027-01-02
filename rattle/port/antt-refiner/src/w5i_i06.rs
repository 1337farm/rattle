//! `WP-5i` refiner slice `w5i_i06`: IsRigid.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice06 { pub index: u32 }
impl RefinerSlice06 { pub const fn new() -> Self { Self { index: 6 } } }
impl Default for RefinerSlice06 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_rigid_head(t: &crate::w5i_i01::Term) -> bool {
    match t { crate::w5i_i01::Term::Var(_) => true, crate::w5i_i01::Term::App(f, _) => is_rigid_head(f), _ => false }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i06() {
        assert_eq!(RefinerSlice06::new().index, 6);
        assert!(is_rigid_head(&crate::w5i_i01::Term::Var(0))); assert!(!is_rigid_head(&crate::w5i_i01::Term::Meta(0)));
    }
}
