//! `WP-5i` refiner slice `w5i_i21`: FaceDepCount.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice21 { pub index: u32 }
impl RefinerSlice21 { pub const fn new() -> Self { Self { index: 21 } } }
impl Default for RefinerSlice21 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn face_dependency_count(store: &crate::w5i_i01::MetaStore) -> usize {
    store.face_mentions.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i21() {
        assert_eq!(RefinerSlice21::new().index, 21);
        assert_eq!(face_dependency_count(&crate::w5i_i01::MetaStore::default()), 0);
    }
}
