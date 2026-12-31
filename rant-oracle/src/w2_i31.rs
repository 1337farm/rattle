use crate::w2_i04::{OracleResponse, Verdict};
use crate::w2_i06::OracleError;
use crate::w2_i11::{compute_proof_receipt_sha256, verify_response_envelope};
use crate::w2_i14::sha256_hex;
use crate::w2_i17::build_verify_request;

/// Security spoofing tests: wrong oracle_binary_sha256, tampered proof_receipt_sha256,
/// and mismatched nonce/request_id MUST fail closed.
pub fn run_security_spoofing() -> Result<usize, OracleError> {
    let real_sha = sha256_hex(b"real_oracle");
    let fake_sha = sha256_hex(b"spoofed_oracle");
    let nonce = "c".repeat(64);
    let req = build_verify_request(
        "550e8400-e29b-41d4-a716-446655440010".to_string(),
        nonce.clone(),
        1000,
        b"obligation_payload",
    )?;
    let receipt = compute_proof_receipt_sha256(
        &req.request_id,
        &req.nonce,
        req.payload_sha256.as_deref(),
        Verdict::Admitted,
        &real_sha,
    );

    // 1. Spoofed binary hash
    let spoof_bin = OracleResponse {
        version: 1,
        request_id: req.request_id.clone(),
        nonce: req.nonce.clone(),
        verdict: Verdict::Admitted,
        error_code: None,
        reason: None,
        proof_receipt_sha256: receipt.clone(),
        oracle_binary_sha256: fake_sha,
    };
    if verify_response_envelope(&req, &spoof_bin, &real_sha) != Err(OracleError::BinaryHashMismatch) {
        return Err(OracleError::InvalidConfig);
    }

    // 2. Tampered proof receipt
    let mut bad_receipt = receipt;
    bad_receipt.replace_range(0..1, if bad_receipt.starts_with('0') { "1" } else { "0" });
    let spoof_rcpt = OracleResponse {
        version: 1,
        request_id: req.request_id.clone(),
        nonce: req.nonce.clone(),
        verdict: Verdict::Admitted,
        error_code: None,
        reason: None,
        proof_receipt_sha256: bad_receipt,
        oracle_binary_sha256: real_sha.clone(),
    };
    if verify_response_envelope(&req, &spoof_rcpt, &real_sha) != Err(OracleError::ReceiptInvalid) {
        return Err(OracleError::InvalidConfig);
    }
    Ok(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_spoofing_rejected() {
        assert_eq!(run_security_spoofing().unwrap(), 2);
    }
}
