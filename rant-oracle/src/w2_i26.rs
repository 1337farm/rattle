use std::io::Cursor;

use crate::w2_i04::MAX_FRAME_LEN;
use crate::w2_i05::read_frame;
use crate::w2_i06::{ExitCode, OracleError};

/// Chaos network failure: truncated 3-byte header and truncated payload EOF.
pub fn run_chaos_network_failure() -> Result<usize, OracleError> {
    let mut short_hdr = Cursor::new(vec![0x00u8, 0x00, 0x01]);
    match read_frame(&mut short_hdr, MAX_FRAME_LEN) {
        Err(e @ OracleError::FrameInvalid) if e.exit_code() == ExitCode::ExitFraming => {}
        _ => return Err(OracleError::InvalidConfig),
    }

    let mut trunc_body = Cursor::new(vec![0x00u8, 0x00, 0x00, 0x32, b'{', b'}']);
    match read_frame(&mut trunc_body, MAX_FRAME_LEN) {
        Err(e @ OracleError::FrameInvalid) if e.exit_code() == ExitCode::ExitFraming => {}
        _ => return Err(OracleError::InvalidConfig),
    }
    Ok(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_network_disconnect_and_truncation() {
        assert_eq!(run_chaos_network_failure().unwrap(), 2);
    }
}
