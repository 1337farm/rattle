use crate::w2_i04::{OracleRequest, OracleResponse, Verdict};
use crate::w2_i06::OracleError;
use crate::w2_i14::sha256_hex;

/// Strict lowercase UUIDv4: `^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`
pub fn is_valid_uuid_v4(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 {
        return false;
    }
    for (i, &c) in b.iter().enumerate() {
        match i {
            8 | 13 | 18 | 23 => {
                if c != b'-' {
                    return false;
                }
            }
            14 => {
                if c != b'4' {
                    return false;
                }
            }
            19 => {
                if !matches!(c, b'8' | b'9' | b'a' | b'b') {
                    return false;
                }
            }
            _ => {
                if !matches!(c, b'0'..=b'9' | b'a'..=b'f') {
                    return false;
                }
            }
        }
    }
    true
}

/// Strict 64-char lowercase hex SHA-256: `^[0-9a-f]{64}$`
pub fn is_valid_sha256_hex(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 64 && b.iter().all(|&c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

const B64_ENC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode_base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut chunks = input.chunks_exact(3);
    for c in &mut chunks {
        let (b0, b1, b2) = match c {
            [x, y, z] => (*x as u32, *y as u32, *z as u32),
            _ => continue,
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        for shift in [18u32, 12, 6, 0] {
            if let Some(&ch) = B64_ENC.get(((n >> shift) & 0x3F) as usize) {
                out.push(ch as char);
            }
        }
    }
    match chunks.remainder() {
        [b0] => {
            let n = (*b0 as u32) << 16;
            for shift in [18u32, 12] {
                if let Some(&ch) = B64_ENC.get(((n >> shift) & 0x3F) as usize) {
                    out.push(ch as char);
                }
            }
            out.push_str("==");
        }
        [b0, b1] => {
            let n = ((*b0 as u32) << 16) | ((*b1 as u32) << 8);
            for shift in [18u32, 12, 6] {
                if let Some(&ch) = B64_ENC.get(((n >> shift) & 0x3F) as usize) {
                    out.push(ch as char);
                }
            }
            out.push('=');
        }
        _ => {}
    }
    out
}

#[inline]
fn b64_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Strict canonical RFC 4648 §3.5 Base64 decoder:
/// rejects empty input, non-multiple-of-4 length, whitespace, misplaced `=`, and non-zero pad bits.
pub fn decode_base64_strict(s: &str) -> Result<Vec<u8>, OracleError> {
    let raw = s.as_bytes();
    if raw.is_empty() || (raw.len() % 4) != 0 {
        return Err(OracleError::JsonInvalid);
    }
    let mut out = Vec::with_capacity((raw.len() / 4) * 3);
    let total_quads = raw.len() / 4;
    for (qi, quad) in raw.chunks_exact(4).enumerate() {
        let is_last = qi + 1 == total_quads;
        let (q0, q1, q2, q3) = match quad {
            [a, b, c, d] => (*a, *b, *c, *d),
            _ => return Err(OracleError::JsonInvalid),
        };
        let v0 = b64_val(q0).ok_or(OracleError::JsonInvalid)?;
        let v1 = b64_val(q1).ok_or(OracleError::JsonInvalid)?;

        if q2 == b'=' && q3 == b'=' {
            if !is_last || (v1 & 0x0F) != 0 {
                return Err(OracleError::JsonInvalid);
            }
            out.push((v0 << 2) | (v1 >> 4));
        } else if q3 == b'=' {
            if !is_last {
                return Err(OracleError::JsonInvalid);
            }
            let v2 = b64_val(q2).ok_or(OracleError::JsonInvalid)?;
            if (v2 & 0x03) != 0 {
                return Err(OracleError::JsonInvalid);
            }
            out.push((v0 << 2) | (v1 >> 4));
            out.push((v1 << 4) | (v2 >> 2));
        } else {
            let v2 = b64_val(q2).ok_or(OracleError::JsonInvalid)?;
            let v3 = b64_val(q3).ok_or(OracleError::JsonInvalid)?;
            out.push((v0 << 2) | (v1 >> 4));
            out.push((v1 << 4) | (v2 >> 2));
            out.push((v2 << 6) | v3);
        }
    }
    Ok(out)
}

/// Canonical receipt preimage per `oracle_ipc.schema.json:5`:
/// `request_id + "\n" + nonce + "\n" + (payload_sha256 or "PING") + "\n" + verdict + "\n" + oracle_binary_sha256`
pub fn compute_proof_receipt_sha256(
    request_id: &str,
    nonce: &str,
    payload_sha256: Option<&str>,
    verdict: Verdict,
    oracle_binary_sha256: &str,
) -> String {
    let payload_field = payload_sha256.unwrap_or("PING");
    let preimage = format!(
        "{request_id}\n{nonce}\n{payload_field}\n{}\n{oracle_binary_sha256}",
        verdict.as_str()
    );
    sha256_hex(preimage.as_bytes())
}

/// Client-side fail-closed verification of every response envelope field & digest.
pub fn verify_response_envelope(
    req: &OracleRequest,
    resp: &OracleResponse,
    expected_oracle_sha256: &str,
) -> Result<(), OracleError> {
    if resp.version != 1 {
        return Err(OracleError::VersionUnsupported);
    }
    if resp.request_id != req.request_id || resp.nonce != req.nonce {
        return Err(OracleError::ReplayNonce);
    }
    if resp.oracle_binary_sha256 != expected_oracle_sha256 {
        return Err(OracleError::BinaryHashMismatch);
    }
    let expected_receipt = compute_proof_receipt_sha256(
        &req.request_id,
        &req.nonce,
        req.payload_sha256.as_deref(),
        resp.verdict,
        expected_oracle_sha256,
    );
    if resp.proof_receipt_sha256 != expected_receipt {
        return Err(OracleError::ReceiptInvalid);
    }
    Ok(())
}
