//! `WP-5e` text slice `w5e_i08`: DecimalScan.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice08 { pub index: u32 }
impl TextSlice08 { pub const fn new() -> Self { Self { index: 8 } } }
impl Default for TextSlice08 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn scan_decimal(s: &str) -> Option<(u64, usize)> {
    let n = s.bytes().take_while(|b| b.is_ascii_digit()).count(); if n == 0 { return None; } s[..n].parse::<u64>().ok().map(|v| (v, n))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i08() {
        assert_eq!(TextSlice08::new().index, 8);
        assert_eq!(scan_decimal("123abc"), Some((123, 3)));
    }
}
