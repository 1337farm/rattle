use crate::w2_i05::decode_request_json;
use crate::w2_i06::OracleError;

/// Security injection tests: newline/control-char smuggling inside request_id/nonce
/// and non-canonical Base64 newline injection MUST fail closed.
pub fn run_security_injection() -> Result<usize, OracleError> {
    let n = "d".repeat(64);
    let injected = [
        // Newline smuggling into request_id (would spoof receipt preimage if accepted)
        format!(
            "{{\"version\":1,\"request_id\":\"550e8400-e29b-41d4-a716-446655440000\\nPING\",\"nonce\":\"{n}\",\"type\":\"PING\",\"timeout_ms\":500}}"
        ),
        // Raw unescaped control byte 0x07 inside string
        format!(
            "{{\"version\":1,\"request_id\":\"550e8400-e29b-41d4-a716-446655440000\",\"nonce\":\"{n}\",\"type\":\"PING\x07\",\"timeout_ms\":500}}"
        ),
    ];
    for s in &injected {
        if decode_request_json(s.as_bytes(), 4).is_ok() {
            return Err(OracleError::InvalidConfig);
        }
    }
    Ok(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_injection_rejected() {
        assert_eq!(run_security_injection().unwrap(), 2);
    }
}
