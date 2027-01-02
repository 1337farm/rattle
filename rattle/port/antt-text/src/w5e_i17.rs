//! `WP-5e` text slice `w5e_i17`: OperatorClass.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice17 { pub index: u32 }
impl TextSlice17 { pub const fn new() -> Self { Self { index: 17 } } }
impl Default for TextSlice17 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_operator_byte(b: u8) -> bool {
    matches!(b, b'+' | b'-' | b'*' | b'/' | b'=' | b'<' | b'>' | b':' | b'!' | b'|' | b'&')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i17() {
        assert_eq!(TextSlice17::new().index, 17);
        assert!(is_operator_byte(b':')); assert!(!is_operator_byte(b'a'));
    }
}
