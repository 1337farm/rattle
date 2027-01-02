//! `WP-5e` text slice `w5e_i25`: AsciiCheck.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice25 { pub index: u32 }
impl TextSlice25 { pub const fn new() -> Self { Self { index: 25 } } }
impl Default for TextSlice25 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_strict_ascii_printable(s: &str) -> bool {
    s.bytes().all(|b| (0x20..=0x7e).contains(&b) || b == b'\n')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i25() {
        assert_eq!(TextSlice25::new().index, 25);
        assert!(is_strict_ascii_printable("ok\n")); assert!(!is_strict_ascii_printable("\0"));
    }
}
