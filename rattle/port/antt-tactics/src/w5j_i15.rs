//! `WP-5j` tactic slice `w5j_i15`: ConstProof.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice15 { pub index: u32 }
impl TacticSlice15 { pub const fn new() -> Self { Self { index: 15 } } }
impl Default for TacticSlice15 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn const_proof() -> crate::w5j_i02::ProofTerm {
    crate::w5j_i02::ProofTerm::Lam(Box::new(crate::w5j_i02::ProofTerm::Lam(Box::new(crate::w5j_i02::ProofTerm::Var(1)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i15() {
        assert_eq!(TacticSlice15::new().index, 15);
        assert!(crate::w5j_i09::is_closed_proof(&const_proof()));
    }
}
