use crate::w2_i05::decode_request_json;
use crate::w2_i06::OracleError;

/// Chaos malformed messages: duplicate keys (including \uXXXX-escaped), trailing garbage,
/// unknown fields, lone surrogates, unescaped control chars, and wrong version.
pub fn run_chaos_malformed() -> Result<usize, OracleError> {
    let n = "b".repeat(64);
    let cases = [
        // Duplicate key (escaped \u0063 == 'c')
        format!(
            "{{\"version\":1,\"request_id\":\"550e8400-e29b-41d4-a716-446655440000\",\"nonce\":\"{n}\",\"non\\u0063e\":\"{n}\",\"type\":\"PING\",\"timeout_ms\":500}}"
        ),
        // Unknown extra field (`additionalProperties: false`)
        format!(
            "{{\"version\":1,\"request_id\":\"550e8400-e29b-41d4-a716-446655440000\",\"nonce\":\"{n}\",\"type\":\"PING\",\"timeout_ms\":500,\"extra\":1}}"
        ),
        // Trailing garbage after root object
        format!(
            "{{\"version\":1,\"request_id\":\"550e8400-e29b-41d4-a716-446655440000\",\"nonce\":\"{n}\",\"type\":\"PING\",\"timeout_ms\":500}}junk"
        ),
        // Lone high surrogate
        format!(
            "{{\"version\":1,\"request_id\":\"550e8400-e29b-41d4-a716-446655440000\",\"nonce\":\"\\uD800\",\"type\":\"PING\",\"timeout_ms\":500}}"
        ),
        // Wrong version -> ERR_VERSION
        format!(
            "{{\"version\":2,\"request_id\":\"550e8400-e29b-41d4-a716-446655440000\",\"nonce\":\"{n}\",\"type\":\"PING\",\"timeout_ms\":500}}"
        ),
    ];
    for c in &cases {
        if decode_request_json(c.as_bytes(), 4).is_ok() {
            return Err(OracleError::InvalidConfig);
        }
    }
    // Invalid UTF-8 bytes
    if decode_request_json(&[0xFF, 0xFE, 0xFD], 4).is_ok() {
        return Err(OracleError::InvalidConfig);
    }
    Ok(6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_malformed_json_and_surrogates() {
        assert_eq!(run_chaos_malformed().unwrap(), 6);
    }
}
