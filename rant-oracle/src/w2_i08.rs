use crate::w2_i06::OracleError;

/// Normative retry budget (`TECHNICAL_CONTRACTS.md` §2.4):
/// `<= 2` retries (3 total attempts) on transient `EAGAIN`/`EINTR` ONLY; `0` on all other errors.
pub const MAX_TRANSIENT_RETRIES: usize = 2;

pub fn retry_transient_io<T, F>(mut op: F) -> Result<T, OracleError>
where
    F: FnMut() -> Result<T, OracleError>,
{
    let mut attempts = 0usize;
    loop {
        match op() {
            Ok(v) => return Ok(v),
            Err(OracleError::TransientIo) if attempts < MAX_TRANSIENT_RETRIES => {
                attempts += 1;
            }
            Err(e) => return Err(e),
        }
    }
}
