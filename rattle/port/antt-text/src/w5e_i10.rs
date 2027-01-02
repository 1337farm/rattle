//! `WP-5e` text slice `w5e_i10`: IdentScan.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice10 { pub index: u32 }
impl TextSlice10 { pub const fn new() -> Self { Self { index: 10 } } }
impl Default for TextSlice10 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn scan_ident(s: &str) -> Option<(&str, usize)> {
    let mut it = s.char_indices(); let (_, c0) = it.next()?; if !(c0.is_ascii_alphabetic() || c0 == '_') { return None; } let end = it.find(|&(_, c)| !(c.is_ascii_alphanumeric() || c == '_')).map_or(s.len(), |(i, _)| i); Some((&s[..end], end))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i10() {
        assert_eq!(TextSlice10::new().index, 10);
        assert_eq!(scan_ident("foo_1+2"), Some(("foo_1", 5)));
    }
}
