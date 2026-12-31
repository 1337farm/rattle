use std::io::Cursor;

use crate::w2_i04::MAX_FRAME_LEN;
use crate::w2_i05::{decode_request_json, read_frame};
use crate::w2_i06::OracleError;

/// Chaos DoS protection: 0-length, 16MiB+1, and u32::MAX length prefixes rejected BEFORE alloc;
/// deep JSON nesting rejected cleanly without stack overflow.
pub fn run_chaos_dos() -> Result<usize, OracleError> {
    let bad_hdrs: [[u8; 4]; 3] = [
        0u32.to_be_bytes(),
        ((MAX_FRAME_LEN as u32) + 1).to_be_bytes(),
        u32::MAX.to_be_bytes(),
    ];
    for hdr in bad_hdrs {
        let mut cur = Cursor::new(hdr);
        if read_frame(&mut cur, MAX_FRAME_LEN) != Err(OracleError::FrameInvalid) {
            return Err(OracleError::InvalidConfig);
        }
    }
    let deep = format!("{}{}", "{\"a\":".repeat(32), "1".to_string() + &"}".repeat(32));
    if decode_request_json(deep.as_bytes(), 4).is_ok() {
        return Err(OracleError::InvalidConfig);
    }
    Ok(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_dos_framing_and_nesting() {
        assert_eq!(run_chaos_dos().unwrap(), 4);
    }
}
