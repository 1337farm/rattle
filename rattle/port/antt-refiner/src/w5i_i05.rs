//! `WP-5i` refiner slice `w5i_i05`: TermSize.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice05 { pub index: u32 }
impl RefinerSlice05 { pub const fn new() -> Self { Self { index: 5 } } }
impl Default for RefinerSlice05 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn term_size(t: &crate::w5i_i01::Term) -> usize {
    match t { crate::w5i_i01::Term::Var(_) | crate::w5i_i01::Term::Meta(_) => 1, crate::w5i_i01::Term::App(a, b) => 1 + term_size(a) + term_size(b), crate::w5i_i01::Term::Face(_, x) | crate::w5i_i01::Term::Guard(_, x) => 1 + term_size(x) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i05() {
        assert_eq!(RefinerSlice05::new().index, 5);
        let t = crate::w5i_i01::Term::App(Box::new(crate::w5i_i01::Term::Var(0)), Box::new(crate::w5i_i01::Term::Meta(1))); assert_eq!(term_size(&t), 3);
    }
}
