//! `WP-5i` refiner slice `w5i_i20`: WaitingCount.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice20 { pub index: u32 }
impl RefinerSlice20 { pub const fn new() -> Self { Self { index: 20 } } }
impl Default for RefinerSlice20 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn waiting_guard_count(store: &crate::w5i_i01::MetaStore) -> usize {
    store.guard_waits.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5i_i20() {
        assert_eq!(RefinerSlice20::new().index, 20);
        assert_eq!(waiting_guard_count(&crate::w5i_i01::MetaStore::default()), 0);
    }
}
