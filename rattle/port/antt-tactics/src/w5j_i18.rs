//! `WP-5j` tactic slice `w5j_i18`: MentionsVar.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice18 { pub index: u32 }
impl TacticSlice18 { pub const fn new() -> Self { Self { index: 18 } } }
impl Default for TacticSlice18 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn proof_mentions_var(t: &crate::w5j_i02::ProofTerm, target: u32) -> bool {
    match t { crate::w5j_i02::ProofTerm::Var(i) => *i == target, crate::w5j_i02::ProofTerm::Lam(b) => proof_mentions_var(b, target + 1), crate::w5j_i02::ProofTerm::App(a, b) => proof_mentions_var(a, target) || proof_mentions_var(b, target) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i18() {
        assert_eq!(TacticSlice18::new().index, 18);
        assert!(proof_mentions_var(&crate::w5j_i02::ProofTerm::Var(2), 2));
    }
}
