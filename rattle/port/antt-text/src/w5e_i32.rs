//! `WP-5e` text slice `w5e_i32`: ArrowSplit.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice32 { pub index: u32 }
impl TextSlice32 { pub const fn new() -> Self { Self { index: 32 } } }
impl Default for TextSlice32 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn split_arrow_type(s: &str) -> Vec<&str> {
    s.split("->").map(str::trim).filter(|p| !p.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5e_i32() {
        assert_eq!(TextSlice32::new().index, 32);
        assert_eq!(split_arrow_type("Nat -> Nat -> Bool"), vec!["Nat", "Nat", "Bool"]);
    }
}
