//! `WP-5e` text slice `w5e_i24`: IndentBlock.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice24 { pub index: u32 }
impl TextSlice24 { pub const fn new() -> Self { Self { index: 24 } } }
impl Default for TextSlice24 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn indent_lines(text: &str, spaces: usize) -> String {
    let pad = " ".repeat(spaces); text.lines().map(|l| format!("{pad}{l}")).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i24() {
        assert_eq!(TextSlice24::new().index, 24);
        assert_eq!(indent_lines("a\nb", 2), "  a\n  b");
    }
}
