//! `WP-5i` refiner slice `w5i_i11`: CollectMetas.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice11 { pub index: u32 }
impl RefinerSlice11 { pub const fn new() -> Self { Self { index: 11 } } }
impl Default for RefinerSlice11 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn collect_metas(t: &crate::w5i_i01::Term) -> Vec<u32> {
    let mut out = Vec::new(); let mut st = vec![t]; while let Some(c) = st.pop() { match c { crate::w5i_i01::Term::Meta(m) => out.push(*m), crate::w5i_i01::Term::App(a, b) => { st.push(b); st.push(a); }, crate::w5i_i01::Term::Face(_, x) | crate::w5i_i01::Term::Guard(_, x) => st.push(x), crate::w5i_i01::Term::Var(_) => {} } } out.sort_unstable(); out.dedup(); out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i11() {
        assert_eq!(RefinerSlice11::new().index, 11);
        assert_eq!(collect_metas(&crate::w5i_i01::Term::Meta(4)), vec![4]);
    }
}
