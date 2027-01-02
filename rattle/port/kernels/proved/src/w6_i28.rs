//! `WP-6 T2` proved-kernel slice `w6_i28`: Strict length-prefixed certificate frame codec.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice28 { pub index: u32 }
impl ProvedKernelSlice28 { pub const fn new() -> Self { Self { index: 28 } } }
impl Default for ProvedKernelSlice28 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError { Truncated, TrailingBytes, TooLarge }

pub const MAX_CERT_FRAME: usize = 1 << 20;

pub fn encode_cert_frame(tag: u8, payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    if payload.len() > MAX_CERT_FRAME { return Err(FrameError::TooLarge); }
    let mut out = Vec::with_capacity(5 + payload.len());
    out.push(tag);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

pub fn decode_cert_frame(bytes: &[u8]) -> Result<(u8, &[u8]), FrameError> {
    if bytes.len() < 5 { return Err(FrameError::Truncated); }
    let tag = bytes[0];
    let len = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]) as usize;
    if len > MAX_CERT_FRAME { return Err(FrameError::TooLarge); }
    if bytes.len() < 5 + len { return Err(FrameError::Truncated); }
    if bytes.len() > 5 + len { return Err(FrameError::TrailingBytes); }
    Ok((tag, &bytes[5..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cert_frame_roundtrips_and_rejects_trailing() {
        let mut f = encode_cert_frame(3, b"ok").unwrap();
        assert_eq!(decode_cert_frame(&f), Ok((3, &b"ok"[..])));
        f.push(0);
        assert_eq!(decode_cert_frame(&f), Err(FrameError::TrailingBytes));
    }
}
