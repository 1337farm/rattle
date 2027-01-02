//! `WP-5g` format slice `w5g_i20`: Magic-header framing check.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice20 { pub index: u32 }
impl FormatSlice20 { pub const fn new() -> Self { Self { index: 20 } } }
impl Default for FormatSlice20 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn has_magic(bytes: &[u8], magic: &[u8]) -> bool {
    bytes.len() >= magic.len() && &bytes[..magic.len()] == magic
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn magic_check_matches_prefix() {
        assert!(has_magic(b"RJT2xxxx", b"RJT2"));
        assert!(!has_magic(b"RJT1xxxx", b"RJT2"));
    }
}
