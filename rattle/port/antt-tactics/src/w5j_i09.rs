//! `WP-5j` tactic slice `w5j_i09`: ProofClosed.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice09 { pub index: u32 }
impl TacticSlice09 { pub const fn new() -> Self { Self { index: 9 } } }
impl Default for TacticSlice09 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_closed_proof(t: &crate::w5j_i02::ProofTerm) -> bool {
    crate::w5j_i08::max_free_var(t, 0).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i09() {
        assert_eq!(TacticSlice09::new().index, 9);
        assert!(is_closed_proof(&crate::w5j_i02::ProofTerm::Lam(Box::new(crate::w5j_i02::ProofTerm::Var(0)))));
    }
}
