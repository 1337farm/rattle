//! `WP-5e` text slice `w5e_i52`: LambdaPrefix.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice52 { pub index: u32 }
impl TextSlice52 { pub const fn new() -> Self { Self { index: 52 } } }
impl Default for TextSlice52 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn strip_lambda_prefix(s: &str) -> Option<&str> {
    s.trim().strip_prefix('\\').or_else(|| s.trim().strip_prefix("λ")).map(str::trim)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i52() {
        assert_eq!(TextSlice52::new().index, 52);
        assert_eq!(strip_lambda_prefix("λ x => x"), Some("x => x"));
    }
}
