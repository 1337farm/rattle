//! `WP-5j` tactic slice `w5j_i08`: ProofMaxFree.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice08 { pub index: u32 }
impl TacticSlice08 { pub const fn new() -> Self { Self { index: 8 } } }
impl Default for TacticSlice08 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn max_free_var(t: &crate::w5j_i02::ProofTerm, depth: u32) -> Option<u32> {
    match t { crate::w5j_i02::ProofTerm::Var(i) => if *i >= depth { Some(*i - depth) } else { None }, crate::w5j_i02::ProofTerm::Lam(b) => max_free_var(b, depth + 1), crate::w5j_i02::ProofTerm::App(a, b) => max_free_var(a, depth).max(max_free_var(b, depth)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i08() {
        assert_eq!(TacticSlice08::new().index, 8);
        assert_eq!(max_free_var(&crate::w5j_i02::ProofTerm::Lam(Box::new(crate::w5j_i02::ProofTerm::Var(0))), 0), None);
    }
}
