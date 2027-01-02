//! `WP-5g` format slice `w5g_i06`: Unsigned LEB128 decoder matching encode_varint_a.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice06 { pub index: u32 }
impl FormatSlice06 { pub const fn new() -> Self { Self { index: 6 } } }
impl Default for FormatSlice06 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarintError { Truncated, Overflow }

pub fn decode_varint(bytes: &[u8]) -> Result<(u64, usize), VarintError> {
    let mut val = 0u64;
    let mut shift = 0u32;
    for (i, &b) in bytes.iter().enumerate() {
        let low = u64::from(b & 0x7f);
        if shift == 63 && low > 1 { return Err(VarintError::Overflow); }
        val |= low << shift;
        if (b & 0x80) == 0 { return Ok((val, i + 1)); }
        shift += 7;
        if shift >= 64 { return Err(VarintError::Overflow); }
    }
    Err(VarintError::Truncated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::w5g_i04::encode_varint_a;
    #[test]
    fn varint_roundtrip_u64_boundaries() {
        for v in [0u64, 1, 127, 128, 16384, u64::MAX] {
            let enc = encode_varint_a(v);
            assert_eq!(decode_varint(&enc), Ok((v, enc.len())));
        }
    }
}
