//! `WP-5j` tactic slice `w5j_i03`: ProofSize.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice03 { pub index: u32 }
impl TacticSlice03 { pub const fn new() -> Self { Self { index: 3 } } }
impl Default for TacticSlice03 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn proof_size(t: &crate::w5j_i02::ProofTerm) -> usize {
    match t { crate::w5j_i02::ProofTerm::Var(_) => 1, crate::w5j_i02::ProofTerm::Lam(b) => 1 + proof_size(b), crate::w5j_i02::ProofTerm::App(a, b) => 1 + proof_size(a) + proof_size(b) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i03() {
        assert_eq!(TacticSlice03::new().index, 3);
        assert_eq!(proof_size(&crate::w5j_i02::ProofTerm::Var(0)), 1);
    }
}
