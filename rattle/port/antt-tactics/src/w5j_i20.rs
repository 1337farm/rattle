//! `WP-5j` tactic slice `w5j_i20`: BetaRedexCheck.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice20 { pub index: u32 }
impl TacticSlice20 { pub const fn new() -> Self { Self { index: 20 } } }
impl Default for TacticSlice20 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_beta_redex(t: &crate::w5j_i02::ProofTerm) -> bool {
    matches!(t, crate::w5j_i02::ProofTerm::App(f, _) if matches!(f.as_ref(), crate::w5j_i02::ProofTerm::Lam(_)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i20() {
        assert_eq!(TacticSlice20::new().index, 20);
        let b = crate::w5j_i02::ProofTerm::App(Box::new(crate::w5j_i14::identity_proof()), Box::new(crate::w5j_i02::ProofTerm::Var(0))); assert!(is_beta_redex(&b));
    }
}
