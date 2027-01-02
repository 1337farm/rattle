//! `WP-5g` format slice `w5g_i24`: Checksummed payload envelope (`[fnv1a:8][payload]`) verifier.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice24 { pub index: u32 }
impl FormatSlice24 { pub const fn new() -> Self { Self { index: 24 } } }
impl Default for FormatSlice24 { fn default() -> Self { Self::new() } }

use crate::w5g_i15::fnv1a_64;

#[must_use]
pub fn seal_checksummed(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&fnv1a_64(payload).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

#[must_use]
pub fn verify_checksummed(frame: &[u8]) -> Option<&[u8]> {
    if frame.len() < 8 { return None; }
    let expected = u64::from_le_bytes([frame[0], frame[1], frame[2], frame[3], frame[4], frame[5], frame[6], frame[7]]);
    let payload = &frame[8..];
    if fnv1a_64(payload) == expected { Some(payload) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checksummed_envelope_detects_bitflip() {
        let mut f = seal_checksummed(b"hello");
        assert_eq!(verify_checksummed(&f), Some(&b"hello"[..]));
        f[9] ^= 1;
        assert_eq!(verify_checksummed(&f), None);
    }
}
