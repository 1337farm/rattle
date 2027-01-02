//! `WP-5g` format slice `w5g_i07`: Strict module-name path-traversal validator.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice07 { pub index: u32 }
impl FormatSlice07 { pub const fn new() -> Self { Self { index: 7 } } }
impl Default for FormatSlice07 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_safe_module_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains("..")
        && !name.contains('\\')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn module_name_blocks_traversal() {
        assert!(is_safe_module_name("Alpha_01.Core"));
        assert!(!is_safe_module_name("../etc"));
        assert!(!is_safe_module_name(""));
    }
}
