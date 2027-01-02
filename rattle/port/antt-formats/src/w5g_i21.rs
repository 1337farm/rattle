//! `WP-5g` format slice `w5g_i21`: Canonical line-ending normalizer (CRLF -> LF).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice21 { pub index: u32 }
impl FormatSlice21 { pub const fn new() -> Self { Self { index: 21 } } }
impl Default for FormatSlice21 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn normalize_lf(input: &str) -> String {
    input.replace("\r\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalize_lf_strips_cr() {
        assert_eq!(normalize_lf("a\r\nb\r\n"), "a\nb\n");
    }
}
