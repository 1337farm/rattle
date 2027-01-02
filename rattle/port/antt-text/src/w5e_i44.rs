//! `WP-5e` text slice `w5e_i44`: PrefixStrip.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice44 { pub index: u32 }
impl TextSlice44 { pub const fn new() -> Self { Self { index: 44 } } }
impl Default for TextSlice44 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn strip_common_indent(s: &str) -> String {
    let min_i = s.lines().filter(|l| !l.trim().is_empty()).map(|l| l.bytes().take_while(|&b| b == b' ').count()).min().unwrap_or(0); s.lines().map(|l| if l.len() >= min_i { &l[min_i..] } else { l.trim_start() }).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i44() {
        assert_eq!(TextSlice44::new().index, 44);
        assert_eq!(strip_common_indent("  a\n    b"), "a\n  b");
    }
}
