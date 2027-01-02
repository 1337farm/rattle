//! `WP-5e` text slice `w5e_i31`: PathStem.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice31 { pub index: u32 }
impl TextSlice31 { pub const fn new() -> Self { Self { index: 31 } } }
impl Default for TextSlice31 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn module_stem(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path).split('.').next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i31() {
        assert_eq!(TextSlice31::new().index, 31);
        assert_eq!(module_stem("a/b/Nat.rant"), "Nat");
    }
}
