//! `WP-5j` tactic slice `w5j_i16`: ShiftIdentity.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice16 { pub index: u32 }
impl TacticSlice16 { pub const fn new() -> Self { Self { index: 16 } } }
impl Default for TacticSlice16 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn shift_zero_is_identity(t: &crate::w5j_i02::ProofTerm) -> bool {
    crate::w5j_i02::shift_proof(t, 0, 0) == *t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i16() {
        assert_eq!(TacticSlice16::new().index, 16);
        assert!(shift_zero_is_identity(&crate::w5j_i14::identity_proof()));
    }
}
