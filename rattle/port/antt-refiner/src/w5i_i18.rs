//! `WP-5i` refiner slice `w5i_i18`: SolvedCount.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice18 { pub index: u32 }
impl RefinerSlice18 { pub const fn new() -> Self { Self { index: 18 } } }
impl Default for RefinerSlice18 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn solved_meta_count(store: &crate::w5i_i01::MetaStore) -> usize {
    store.solutions.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i18() {
        assert_eq!(RefinerSlice18::new().index, 18);
        assert_eq!(solved_meta_count(&crate::w5i_i01::MetaStore::default()), 0);
    }
}
