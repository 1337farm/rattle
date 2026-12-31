use crate::w2_i04::{OracleResponse, Verdict};
use crate::w2_i06::ErrorCode;
use crate::w2_i11::compute_proof_receipt_sha256;

/// Synthesizes a schema-valid fail-closed ERROR response envelope with signed receipt.
pub fn build_fail_closed_response(
    request_id: &str,
    nonce: &str,
    payload_sha256: Option<&str>,
    error_code: ErrorCode,
    reason: &str,
    oracle_binary_sha256: &str,
) -> OracleResponse {
    let receipt = compute_proof_receipt_sha256(
        request_id,
        nonce,
        payload_sha256,
        Verdict::Error,
        oracle_binary_sha256,
    );
    OracleResponse {
        version: 1,
        request_id: request_id.to_string(),
        nonce: nonce.to_string(),
        verdict: Verdict::Error,
        error_code: Some(error_code),
        reason: Some(reason.to_string()),
        proof_receipt_sha256: receipt,
        oracle_binary_sha256: oracle_binary_sha256.to_string(),
    }
}
