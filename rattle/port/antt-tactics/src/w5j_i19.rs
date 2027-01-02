//! `WP-5j` tactic slice `w5j_i19`: EtaReducible.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice19 { pub index: u32 }
impl TacticSlice19 { pub const fn new() -> Self { Self { index: 19 } } }
impl Default for TacticSlice19 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_eta_redex(t: &crate::w5j_i02::ProofTerm) -> bool {
    if let crate::w5j_i02::ProofTerm::Lam(b) = t { if let crate::w5j_i02::ProofTerm::App(f, a) = b.as_ref() { return matches!(a.as_ref(), crate::w5j_i02::ProofTerm::Var(0)) && !crate::w5j_i18::proof_mentions_var(f, 0); } } false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i19() {
        assert_eq!(TacticSlice19::new().index, 19);
        let eta = crate::w5j_i02::ProofTerm::Lam(Box::new(crate::w5j_i02::ProofTerm::App(Box::new(crate::w5j_i02::ProofTerm::Var(1)), Box::new(crate::w5j_i02::ProofTerm::Var(0))))); assert!(is_eta_redex(&eta));
    }
}
