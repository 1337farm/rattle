//! `WP-5j` tactic slice `w5j_i04`: ProofDepth.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice04 { pub index: u32 }
impl TacticSlice04 { pub const fn new() -> Self { Self { index: 4 } } }
impl Default for TacticSlice04 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn proof_depth(t: &crate::w5j_i02::ProofTerm) -> usize {
    match t { crate::w5j_i02::ProofTerm::Var(_) => 1, crate::w5j_i02::ProofTerm::Lam(b) => 1 + proof_depth(b), crate::w5j_i02::ProofTerm::App(a, b) => 1 + proof_depth(a).max(proof_depth(b)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i04() {
        assert_eq!(TacticSlice04::new().index, 4);
        assert_eq!(proof_depth(&crate::w5j_i02::ProofTerm::Lam(Box::new(crate::w5j_i02::ProofTerm::Var(0)))), 2);
    }
}
