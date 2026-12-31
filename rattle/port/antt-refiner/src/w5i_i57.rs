//! `WP-5i` refiner slice module `w5i_i57` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i57`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice57 {
    pub index: u32,
}

impl RefinerSlice57 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 57 }
    }
}

impl Default for RefinerSlice57 {
    fn default() -> Self {
        Self::new()
    }
}
