//! `WP-5i` refiner slice module `w5i_i29` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i29`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice29 {
    pub index: u32,
}

impl RefinerSlice29 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 29 }
    }
}

impl Default for RefinerSlice29 {
    fn default() -> Self {
        Self::new()
    }
}
