//! `WP-5e` text slice `w5e_i51`: ProjectionSplit.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice51 { pub index: u32 }
impl TextSlice51 { pub const fn new() -> Self { Self { index: 51 } } }
impl Default for TextSlice51 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn split_projection(s: &str) -> Option<(&str, &str)> {
    let (a, b) = s.rsplit_once('.')?; if a.is_empty() || b.is_empty() { None } else { Some((a, b)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i51() {
        assert_eq!(TextSlice51::new().index, 51);
        assert_eq!(split_projection("rec.field"), Some(("rec", "field")));
    }
}
