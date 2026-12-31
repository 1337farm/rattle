//! `WP-5i` refiner slice module `w5i_i24` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i24`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice24 {
    pub index: u32,
}

impl RefinerSlice24 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 24 }
    }
}

impl Default for RefinerSlice24 {
    fn default() -> Self {
        Self::new()
    }
}
