//! `WP-5i` refiner slice `w5i_i13`: CollectGuards.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice13 { pub index: u32 }
impl RefinerSlice13 { pub const fn new() -> Self { Self { index: 13 } } }
impl Default for RefinerSlice13 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn collect_guards(t: &crate::w5i_i01::Term) -> Vec<u32> {
    let mut out = Vec::new(); let mut st = vec![t]; while let Some(c) = st.pop() { match c { crate::w5i_i01::Term::Guard(g, x) => { out.push(*g); st.push(x); }, crate::w5i_i01::Term::App(a, b) => { st.push(b); st.push(a); }, crate::w5i_i01::Term::Face(_, x) => st.push(x), _ => {} } } out.sort_unstable(); out.dedup(); out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i13() {
        assert_eq!(RefinerSlice13::new().index, 13);
        assert_eq!(collect_guards(&crate::w5i_i01::Term::Guard(5, Box::new(crate::w5i_i01::Term::Var(0)))), vec![5]);
    }
}
