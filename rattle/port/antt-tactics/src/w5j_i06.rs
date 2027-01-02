//! `WP-5j` tactic slice `w5j_i06`: ProofIsApp.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice06 { pub index: u32 }
impl TacticSlice06 { pub const fn new() -> Self { Self { index: 6 } } }
impl Default for TacticSlice06 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_app(t: &crate::w5j_i02::ProofTerm) -> bool {
    matches!(t, crate::w5j_i02::ProofTerm::App(_, _))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i06() {
        assert_eq!(TacticSlice06::new().index, 6);
        assert!(!is_app(&crate::w5j_i02::ProofTerm::Var(0)));
    }
}
