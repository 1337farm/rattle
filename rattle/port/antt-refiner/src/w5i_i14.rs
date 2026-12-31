//! `WP-5i` refiner slice module `w5i_i14` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i14`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice14 {
    pub index: u32,
}

impl RefinerSlice14 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 14 }
    }
}

impl Default for RefinerSlice14 {
    fn default() -> Self {
        Self::new()
    }
}
