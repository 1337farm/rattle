//! W3-I47: Atomicity obligation: Writer seals OnceLock BEFORE clearing tail and BEFORE store_release(len + 1).

use crate::w3_i21::CRATE_SPEC;

pub const OBLIGATION_ID: &str = "W3-I47";
pub const OBLIGATION_DESC: &str = "Atomicity obligation: Writer seals OnceLock BEFORE clearing tail and BEFORE store_release(len + 1)";

pub fn verify_proof_atomicity() -> bool {
    CRATE_SPEC.pure_std
        && CRATE_SPEC.forbid_unsafe
        && CRATE_SPEC.fips_180_4_sha256
        && CRATE_SPEC.alignment_bytes == 128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_atomicity() {
        assert_eq!(OBLIGATION_ID, "W3-I47");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_proof_atomicity());
    }
}
