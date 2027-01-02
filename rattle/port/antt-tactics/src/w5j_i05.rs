//! `WP-5j` tactic slice `w5j_i05`: ProofIsLam.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice05 { pub index: u32 }
impl TacticSlice05 { pub const fn new() -> Self { Self { index: 5 } } }
impl Default for TacticSlice05 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_lam(t: &crate::w5j_i02::ProofTerm) -> bool {
    matches!(t, crate::w5j_i02::ProofTerm::Lam(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i05() {
        assert_eq!(TacticSlice05::new().index, 5);
        assert!(is_lam(&crate::w5j_i02::ProofTerm::Lam(Box::new(crate::w5j_i02::ProofTerm::Var(0)))));
    }
}
