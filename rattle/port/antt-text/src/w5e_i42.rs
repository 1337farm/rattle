//! `WP-5e` text slice `w5e_i42`: ColumnClamp.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice42 { pub index: u32 }
impl TextSlice42 { pub const fn new() -> Self { Self { index: 42 } } }
impl Default for TextSlice42 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn clamp_column(line: &str, col: usize) -> usize {
    col.min(line.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i42() {
        assert_eq!(TextSlice42::new().index, 42);
        assert_eq!(clamp_column("hi", 99), 2);
    }
}
