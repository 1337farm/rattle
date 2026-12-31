use std::os::unix::net::UnixStream;
use std::time::Duration;

use crate::w2_i06::OracleError;

pub const MIN_TIMEOUT_MS: u64 = 100;
pub const MAX_TIMEOUT_MS: u64 = 300_000;

/// Validates `timeout_ms` in `[100, 300_000]` and clamps to `min(request, harness_cap_ms)`.
pub fn clamp_timeout_ms(request_ms: u64, harness_cap_ms: u64) -> Result<u64, OracleError> {
    if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&request_ms) {
        return Err(OracleError::Timeout);
    }
    if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&harness_cap_ms) {
        return Err(OracleError::InvalidConfig);
    }
    Ok(request_ms.min(harness_cap_ms))
}

pub fn apply_stream_timeout(stream: &UnixStream, dur: Duration) -> Result<(), OracleError> {
    stream
        .set_read_timeout(Some(dur))
        .map_err(|_| OracleError::Timeout)?;
    stream
        .set_write_timeout(Some(dur))
        .map_err(|_| OracleError::Timeout)?;
    Ok(())
}
