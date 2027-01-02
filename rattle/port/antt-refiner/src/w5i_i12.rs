//! `WP-5i` refiner slice `w5i_i12`: CollectVars.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice12 { pub index: u32 }
impl RefinerSlice12 { pub const fn new() -> Self { Self { index: 12 } } }
impl Default for RefinerSlice12 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn collect_vars(t: &crate::w5i_i01::Term) -> Vec<u32> {
    let mut out = Vec::new(); let mut st = vec![t]; while let Some(c) = st.pop() { match c { crate::w5i_i01::Term::Var(v) => out.push(*v), crate::w5i_i01::Term::App(a, b) => { st.push(b); st.push(a); }, crate::w5i_i01::Term::Face(_, x) | crate::w5i_i01::Term::Guard(_, x) => st.push(x), crate::w5i_i01::Term::Meta(_) => {} } } out.sort_unstable(); out.dedup(); out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i12() {
        assert_eq!(RefinerSlice12::new().index, 12);
        assert_eq!(collect_vars(&crate::w5i_i01::Term::Var(2)), vec![2]);
    }
}
