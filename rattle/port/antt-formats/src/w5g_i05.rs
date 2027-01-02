//! `WP-5g` format slice `w5g_i05`: Canonical lowercase hex encoder & strict decoder.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice05 { pub index: u32 }
impl FormatSlice05 { pub const fn new() -> Self { Self { index: 5 } } }
impl Default for FormatSlice05 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HexError { OddLength, InvalidDigit(u8) }

#[must_use]
pub fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn decode_hex(s: &str) -> Result<Vec<u8>, HexError> {
    let raw = s.as_bytes();
    if raw.len() % 2 != 0 { return Err(HexError::OddLength); }
    let mut out = Vec::with_capacity(raw.len() / 2);
    let nib = |c: u8| match c {
        b'0'..=b'9' => Ok(c - b'0'),
        b'a'..=b'f' => Ok(c - b'a' + 10),
        b'A'..=b'F' => Ok(c - b'A' + 10),
        _ => Err(HexError::InvalidDigit(c)),
    };
    for pair in raw.chunks_exact(2) {
        out.push((nib(pair[0])? << 4) | nib(pair[1])?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_roundtrip_and_reject_bad() {
        let enc = encode_hex(&[0xde, 0xad, 0x05]);
        assert_eq!(enc, "dead05");
        assert_eq!(decode_hex(&enc), Ok(vec![0xde, 0xad, 0x05]));
        assert_eq!(decode_hex("abc"), Err(HexError::OddLength));
    }
}
