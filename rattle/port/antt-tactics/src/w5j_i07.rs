//! `WP-5j` tactic slice `w5j_i07`: ProofIsVar.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice07 { pub index: u32 }
impl TacticSlice07 { pub const fn new() -> Self { Self { index: 7 } } }
impl Default for TacticSlice07 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_var(t: &crate::w5j_i02::ProofTerm) -> bool {
    matches!(t, crate::w5j_i02::ProofTerm::Var(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i07() {
        assert_eq!(TacticSlice07::new().index, 7);
        assert!(is_var(&crate::w5j_i02::ProofTerm::Var(1)));
    }
}
