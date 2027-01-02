//! `WP-5e` text slice `w5e_i09`: HexScan.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice09 { pub index: u32 }
impl TextSlice09 { pub const fn new() -> Self { Self { index: 9 } } }
impl Default for TextSlice09 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn scan_hex_u64(s: &str) -> Option<(u64, usize)> {
    let rest = s.strip_prefix("0x")?; let n = rest.bytes().take_while(|b| b.is_ascii_hexdigit()).count(); if n == 0 { return None; } u64::from_str_radix(&rest[..n], 16).ok().map(|v| (v, n + 2))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i09() {
        assert_eq!(TextSlice09::new().index, 9);
        assert_eq!(scan_hex_u64("0x2a!"), Some((42, 4)));
    }
}
