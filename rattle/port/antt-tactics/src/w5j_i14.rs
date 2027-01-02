//! `WP-5j` tactic slice `w5j_i14`: IdProof.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice14 { pub index: u32 }
impl TacticSlice14 { pub const fn new() -> Self { Self { index: 14 } } }
impl Default for TacticSlice14 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn identity_proof() -> crate::w5j_i02::ProofTerm {
    crate::w5j_i02::ProofTerm::Lam(Box::new(crate::w5j_i02::ProofTerm::Var(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i14() {
        assert_eq!(TacticSlice14::new().index, 14);
        assert!(crate::w5j_i09::is_closed_proof(&identity_proof()));
    }
}
