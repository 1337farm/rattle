//! `WP-5i` refiner slice `w5i_i10`: AppArity.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice10 { pub index: u32 }
impl RefinerSlice10 { pub const fn new() -> Self { Self { index: 10 } } }
impl Default for RefinerSlice10 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn app_spine_arity(t: &crate::w5i_i01::Term) -> usize {
    let mut n = 0; let mut cur = t; while let crate::w5i_i01::Term::App(f, _) = cur { n += 1; cur = f; } n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i10() {
        assert_eq!(RefinerSlice10::new().index, 10);
        let t = crate::w5i_i01::Term::App(Box::new(crate::w5i_i01::Term::Var(0)), Box::new(crate::w5i_i01::Term::Var(1))); assert_eq!(app_spine_arity(&t), 1);
    }
}
