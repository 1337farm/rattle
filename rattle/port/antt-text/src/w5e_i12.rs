//! `WP-5e` text slice `w5e_i12`: IndentLevel.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice12 { pub index: u32 }
impl TextSlice12 { pub const fn new() -> Self { Self { index: 12 } } }
impl Default for TextSlice12 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn leading_spaces(line: &str) -> usize {
    line.bytes().take_while(|&b| b == b' ').count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i12() {
        assert_eq!(TextSlice12::new().index, 12);
        assert_eq!(leading_spaces("    def"), 4);
    }
}
