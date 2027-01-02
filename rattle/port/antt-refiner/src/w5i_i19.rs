//! `WP-5i` refiner slice `w5i_i19`: IsSolved.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice19 { pub index: u32 }
impl RefinerSlice19 { pub const fn new() -> Self { Self { index: 19 } } }
impl Default for RefinerSlice19 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn is_meta_solved(store: &crate::w5i_i01::MetaStore, id: u32) -> bool {
    store.solutions.contains_key(&id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i19() {
        assert_eq!(RefinerSlice19::new().index, 19);
        assert!(!is_meta_solved(&crate::w5i_i01::MetaStore::default(), 0));
    }
}
