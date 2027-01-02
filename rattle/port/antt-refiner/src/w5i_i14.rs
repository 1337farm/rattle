//! `WP-5i` refiner slice `w5i_i14`: CollectFaces.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice14 { pub index: u32 }
impl RefinerSlice14 { pub const fn new() -> Self { Self { index: 14 } } }
impl Default for RefinerSlice14 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn collect_faces(t: &crate::w5i_i01::Term) -> Vec<u32> {
    let mut out = Vec::new(); let mut st = vec![t]; while let Some(c) = st.pop() { match c { crate::w5i_i01::Term::Face(f, x) => { out.push(*f); st.push(x); }, crate::w5i_i01::Term::App(a, b) => { st.push(b); st.push(a); }, crate::w5i_i01::Term::Guard(_, x) => st.push(x), _ => {} } } out.sort_unstable(); out.dedup(); out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i14() {
        assert_eq!(RefinerSlice14::new().index, 14);
        assert_eq!(collect_faces(&crate::w5i_i01::Term::Face(8, Box::new(crate::w5i_i01::Term::Var(0)))), vec![8]);
    }
}
