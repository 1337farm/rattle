//! `WP-5g` format slice `w5g_i16`: Length-prefixed record stream encoder & decoder.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice16 { pub index: u32 }
impl FormatSlice16 { pub const fn new() -> Self { Self { index: 16 } } }
impl Default for FormatSlice16 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordStreamError { Truncated }

#[must_use]
pub fn encode_records(records: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for r in records {
        out.extend_from_slice(&(r.len() as u32).to_le_bytes());
        out.extend_from_slice(r);
    }
    out
}

pub fn decode_records(mut data: &[u8]) -> Result<Vec<&[u8]>, RecordStreamError> {
    let mut out = Vec::new();
    while !data.is_empty() {
        if data.len() < 4 { return Err(RecordStreamError::Truncated); }
        let len = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
        data = &data[4..];
        if data.len() < len { return Err(RecordStreamError::Truncated); }
        out.push(&data[..len]);
        data = &data[len..];
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn record_stream_roundtrips() {
        let raw = encode_records(&[b"one", b"two"]);
        assert_eq!(decode_records(&raw), Ok(vec![&b"one"[..], &b"two"[..]]));
    }
}
