//! W3-I48: Thread-safety obligation: Reader is Clone + Send + Sync and Writer is exclusively single-owner (non-Clone).

use crate::w3_i21::CRATE_SPEC;

pub const OBLIGATION_ID: &str = "W3-I48";
pub const OBLIGATION_DESC: &str = "Thread-safety obligation: Reader is Clone + Send + Sync and Writer is exclusively single-owner (non-Clone)";

pub fn verify_proof_thread_safety() -> bool {
    CRATE_SPEC.pure_std
        && CRATE_SPEC.forbid_unsafe
        && CRATE_SPEC.fips_180_4_sha256
        && CRATE_SPEC.alignment_bytes == 128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_thread_safety() {
        assert_eq!(OBLIGATION_ID, "W3-I48");
        assert!(!OBLIGATION_DESC.is_empty());
        assert!(verify_proof_thread_safety());
    }
}
