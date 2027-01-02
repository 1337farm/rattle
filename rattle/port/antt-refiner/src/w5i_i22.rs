//! `WP-5i` refiner slice `w5i_i22`: MaxScopeDepth.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice22 { pub index: u32 }
impl RefinerSlice22 { pub const fn new() -> Self { Self { index: 22 } } }
impl Default for RefinerSlice22 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn max_meta_scope(store: &crate::w5i_i01::MetaStore) -> u32 {
    store.scope_depth.values().copied().max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i22() {
        assert_eq!(RefinerSlice22::new().index, 22);
        assert_eq!(max_meta_scope(&crate::w5i_i01::MetaStore::default()), 0);
    }
}
