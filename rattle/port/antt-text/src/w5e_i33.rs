//! `WP-5e` text slice `w5e_i33`: BinderParse.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice33 { pub index: u32 }
impl TextSlice33 { pub const fn new() -> Self { Self { index: 33 } } }
impl Default for TextSlice33 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn parse_simple_binder(s: &str) -> Option<(&str, &str)> {
    let inner = s.trim().strip_prefix('(')?.strip_suffix(')')?; let (n, t) = inner.split_once(':')?; Some((n.trim(), t.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i33() {
        assert_eq!(TextSlice33::new().index, 33);
        assert_eq!(parse_simple_binder("(x : Nat)"), Some(("x", "Nat")));
    }
}
