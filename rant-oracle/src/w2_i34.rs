use std::time::Instant;

use crate::w2_i01::OracleServer;
use crate::w2_i04::{OracleRequest, RequestType, Verdict};
use crate::w2_i06::{ErrorCode, OracleError};
use crate::w2_i11::encode_base64;
use crate::w2_i16::MockClock;
use crate::w2_i21::test_config;

/// AnTT trust-boundary obligation:
/// Mismatched `payload_sha256` across the untrusted Rant -> trusted Oracle boundary
/// MUST return `ERR_HASH_MISMATCH` and NEVER invoke the verifier.
pub fn check_trust_boundary() -> Result<(), OracleError> {
    let mut srv = OracleServer::new(test_config(None), |_| true)?;
    let clock = MockClock::new(Instant::now());
    let req = OracleRequest {
        version: 1,
        request_id: "550e8400-e29b-41d4-a716-446655440030".to_string(),
        nonce: "3".repeat(64),
        req_type: RequestType::Verify,
        timeout_ms: 1000,
        payload_sha256: Some("0".repeat(64)),
        obligation: Some(encode_base64(b"tampered_bytes")),
    };
    let resp = srv.process_request(&req, &clock);
    if resp.verdict != Verdict::Error || resp.error_code != Some(ErrorCode::ErrHashMismatch) {
        return Err(OracleError::InvalidConfig);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_obligation_trust_boundary() {
        assert!(check_trust_boundary().is_ok());
    }
}
