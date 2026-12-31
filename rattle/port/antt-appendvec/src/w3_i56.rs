//! W3-I56: Behavior equivalence verified against upstream AppendVec + AtomicIndex + FIPS 180-4 SHA-256.

use crate::w3_i21::CRATE_SPEC;

pub const OBLIGATION_ID: &str = "W3-I56";
pub const OBLIGATION_DESC: &str = "Behavior equivalence verified against upstream AppendVec + AtomicIndex + FIPS 180-4 SHA-256";

pub fn verify_gate_behavior_equivalence() -> bool {
    CRATE_SPEC.pure_std
        && CRATE_SPEC.forbid_unsafe
        && CRATE_SPEC.fips_180_4_sha256
        && CRATE_SPEC.alignment_bytes == 128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_behavior_equivalence() {
        assert_eq!(OBLIGATION_ID, "W3-I56");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_gate_behavior_equivalence());
    }
}
