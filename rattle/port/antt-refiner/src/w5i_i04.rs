//! `WP-5i` refiner slice `w5i_i04`: TermDepth.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice04 { pub index: u32 }
impl RefinerSlice04 { pub const fn new() -> Self { Self { index: 4 } } }
impl Default for RefinerSlice04 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn term_depth(t: &crate::w5i_i01::Term) -> usize {
    match t { crate::w5i_i01::Term::Var(_) | crate::w5i_i01::Term::Meta(_) => 1, crate::w5i_i01::Term::App(a, b) => 1 + term_depth(a).max(term_depth(b)), crate::w5i_i01::Term::Face(_, x) | crate::w5i_i01::Term::Guard(_, x) => 1 + term_depth(x) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i04() {
        assert_eq!(RefinerSlice04::new().index, 4);
        assert_eq!(term_depth(&crate::w5i_i01::Term::Var(0)), 1);
    }
}
