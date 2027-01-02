//! `WP-5g` format slice `w5g_i19`: Checked little-endian scalar reader.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice19 { pub index: u32 }
impl FormatSlice19 { pub const fn new() -> Self { Self { index: 19 } } }
impl Default for FormatSlice19 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndianError { Truncated }

pub fn read_le_u32(data: &[u8], offset: usize) -> Result<u32, EndianError> {
    let end = offset.checked_add(4).ok_or(EndianError::Truncated)?;
    let s = data.get(offset..end).ok_or(EndianError::Truncated)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

pub fn read_le_u64(data: &[u8], offset: usize) -> Result<u64, EndianError> {
    let end = offset.checked_add(8).ok_or(EndianError::Truncated)?;
    let s = data.get(offset..end).ok_or(EndianError::Truncated)?;
    Ok(u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn le_reader_bounds_checked() {
        assert_eq!(read_le_u32(&42u32.to_le_bytes(), 0), Ok(42));
        assert_eq!(read_le_u64(&[0u8; 4], 0), Err(EndianError::Truncated));
    }
}
