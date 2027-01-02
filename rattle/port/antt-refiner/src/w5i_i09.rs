//! `WP-5i` refiner slice `w5i_i09`: HeadVar.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice09 { pub index: u32 }
impl RefinerSlice09 { pub const fn new() -> Self { Self { index: 9 } } }
impl Default for RefinerSlice09 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn head_var_id(t: &crate::w5i_i01::Term) -> Option<u32> {
    match t { crate::w5i_i01::Term::Var(v) => Some(*v), crate::w5i_i01::Term::App(f, _) => head_var_id(f), _ => None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i09() {
        assert_eq!(RefinerSlice09::new().index, 9);
        assert_eq!(head_var_id(&crate::w5i_i01::Term::Var(3)), Some(3));
    }
}
