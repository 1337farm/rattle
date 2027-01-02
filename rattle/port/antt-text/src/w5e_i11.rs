//! `WP-5e` text slice `w5e_i11`: DelimBalance.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice11 { pub index: u32 }
impl TextSlice11 { pub const fn new() -> Self { Self { index: 11 } } }
impl Default for TextSlice11 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_balanced_delims(s: &str) -> bool {
    let mut st = Vec::new(); for b in s.bytes() { match b { b'(' | b'[' | b'{' => st.push(b), b')' => if st.pop() != Some(b'(') { return false; }, b']' => if st.pop() != Some(b'[') { return false; }, b'}' => if st.pop() != Some(b'{') { return false; }, _ => {} } } st.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i11() {
        assert_eq!(TextSlice11::new().index, 11);
        assert!(is_balanced_delims("(a[b]{c})")); assert!(!is_balanced_delims("(a]"));
    }
}
