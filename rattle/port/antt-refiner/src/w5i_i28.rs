//! `WP-5i` refiner slice module `w5i_i28` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i28`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice28 {
    pub index: u32,
}

impl RefinerSlice28 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 28 }
    }
}

impl Default for RefinerSlice28 {
    fn default() -> Self {
        Self::new()
    }
}
