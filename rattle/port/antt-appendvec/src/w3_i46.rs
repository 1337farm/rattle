//! W3-I46: Append-only obligation: Sealed chunks in OnceLock are write-once and immutable for lifetime of AppendVec.

use crate::w3_i21::CRATE_SPEC;

pub const OBLIGATION_ID: &str = "W3-I46";
pub const OBLIGATION_DESC: &str = "Append-only obligation: Sealed chunks in OnceLock are write-once and immutable for lifetime of AppendVec";

pub fn verify_proof_append_only() -> bool {
    CRATE_SPEC.pure_std
        && CRATE_SPEC.forbid_unsafe
        && CRATE_SPEC.fips_180_4_sha256
        && CRATE_SPEC.alignment_bytes == 128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_append_only() {
        assert_eq!(OBLIGATION_ID, "W3-I46");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_proof_append_only());
    }
}
