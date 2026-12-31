use std::time::Duration;

use crate::w2_i04::{OracleRequest, RequestType};
use crate::w2_i06::OracleError;
use crate::w2_i07::{MAX_TIMEOUT_MS, MIN_TIMEOUT_MS};
use crate::w2_i11::{encode_base64, is_valid_sha256_hex, is_valid_uuid_v4};
use crate::w2_i14::sha256_hex;

#[derive(Debug, Clone)]
pub struct OracleConfig {
    pub oracle_binary_sha256: String,
    pub expected_peer_uid: Option<u32>,
    pub replay_capacity: usize,
    pub replay_ttl: Duration,
    pub harness_cap_ms: u64,
    pub audit_capacity: usize,
    pub hash_seed: u64,
}

impl OracleConfig {
    pub fn validate(&self) -> Result<(), OracleError> {
        if !is_valid_sha256_hex(&self.oracle_binary_sha256) {
            return Err(OracleError::InvalidConfig);
        }
        if self.replay_capacity == 0 || self.replay_ttl.is_zero() {
            return Err(OracleError::InvalidConfig);
        }
        if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&self.harness_cap_ms) {
            return Err(OracleError::InvalidConfig);
        }
        Ok(())
    }
}

pub fn build_verify_request(
    request_id: String,
    nonce: String,
    timeout_ms: u64,
    raw_obligation: &[u8],
) -> Result<OracleRequest, OracleError> {
    if !is_valid_uuid_v4(&request_id) || !is_valid_sha256_hex(&nonce) || raw_obligation.is_empty() {
        return Err(OracleError::JsonInvalid);
    }
    if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
        return Err(OracleError::Timeout);
    }
    Ok(OracleRequest {
        version: 1,
        request_id,
        nonce,
        req_type: RequestType::Verify,
        timeout_ms,
        payload_sha256: Some(sha256_hex(raw_obligation)),
        obligation: Some(encode_base64(raw_obligation)),
    })
}

pub fn build_ping_request(
    request_id: String,
    nonce: String,
    timeout_ms: u64,
) -> Result<OracleRequest, OracleError> {
    if !is_valid_uuid_v4(&request_id) || !is_valid_sha256_hex(&nonce) {
        return Err(OracleError::JsonInvalid);
    }
    if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
        return Err(OracleError::Timeout);
    }
    Ok(OracleRequest {
        version: 1,
        request_id,
        nonce,
        req_type: RequestType::Ping,
        timeout_ms,
        payload_sha256: None,
        obligation: None,
    })
}
