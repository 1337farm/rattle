use crate::w2_i04::{OracleRequest, RequestType, Verdict, encode_request_json};
use crate::w2_i05::decode_request_json;
use crate::w2_i06::OracleError;
use crate::w2_i11::{
    compute_proof_receipt_sha256, decode_base64_strict, encode_base64, is_valid_sha256_hex,
    is_valid_uuid_v4,
};
use crate::w2_i14::sha256_hex;

/// Verifies FIPS 180-4 NIST SHA-256 vectors, canonical Base64, UUIDv4, and JSON roundtrip.
pub fn run_unit_protocol() -> Result<usize, OracleError> {
    if sha256_hex(b"") != "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855" {
        return Err(OracleError::HashMismatch);
    }
    if sha256_hex(b"abc") != "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" {
        return Err(OracleError::HashMismatch);
    }
    let b64 = encode_base64(b"hello rant");
    if decode_base64_strict(&b64)? != b"hello rant" {
        return Err(OracleError::JsonInvalid);
    }
    // Reject non-canonical Base64 padding bits (`AB==` has low 4 bits of 'B' = 1 != 0)
    if decode_base64_strict("AB==").is_ok()
        || decode_base64_strict("====").is_ok()
        || decode_base64_strict("AA=A").is_ok()
    {
        return Err(OracleError::JsonInvalid);
    }
    if !is_valid_uuid_v4("550e8400-e29b-41d4-a716-446655440000")
        || is_valid_uuid_v4("550e8400-e29b-51d4-a716-446655440000")
        || is_valid_uuid_v4("550e8400-e29b-41d4-7716-446655440000")
        || is_valid_uuid_v4("550E8400-e29b-41d4-a716-446655440000")
    {
        return Err(OracleError::JsonInvalid);
    }
    let nonce = "a".repeat(64);
    if !is_valid_sha256_hex(&nonce) || is_valid_sha256_hex(&"A".repeat(64)) {
        return Err(OracleError::JsonInvalid);
    }
    let req = OracleRequest {
        version: 1,
        request_id: "550e8400-e29b-41d4-a716-446655440000".to_string(),
        nonce: nonce.clone(),
        req_type: RequestType::Verify,
        timeout_ms: 1500,
        payload_sha256: Some(sha256_hex(b"hello rant")),
        obligation: Some(b64),
    };
    let json = encode_request_json(&req);
    let parsed = decode_request_json(json.as_bytes(), 4)?;
    if parsed != req {
        return Err(OracleError::JsonInvalid);
    }
    // Canonical receipt preimage differentiates PING from empty payload
    let r_ping = compute_proof_receipt_sha256(&req.request_id, &nonce, None, Verdict::Admitted, &nonce);
    let r_empty = compute_proof_receipt_sha256(&req.request_id, &nonce, Some(""), Verdict::Admitted, &nonce);
    if r_ping == r_empty {
        return Err(OracleError::ReceiptInvalid);
    }
    Ok(6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_message_protocol_and_crypto() {
        assert_eq!(run_unit_protocol().unwrap(), 6);
    }
}
