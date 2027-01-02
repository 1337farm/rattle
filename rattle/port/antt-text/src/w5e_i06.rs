//! `WP-5e` text slice `w5e_i06`: LineComment.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice06 { pub index: u32 }
impl TextSlice06 { pub const fn new() -> Self { Self { index: 6 } } }
impl Default for TextSlice06 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn strip_line_comment(line: &str) -> &str {
    line.split("--").next().unwrap_or(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i06() {
        assert_eq!(TextSlice06::new().index, 6);
        assert_eq!(strip_line_comment("x -- note"), "x ");
    }
}
