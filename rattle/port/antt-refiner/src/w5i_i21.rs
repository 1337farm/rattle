//! `WP-5i` refiner slice module `w5i_i21` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice21 {
    pub index: u32,
}

impl RefinerSlice21 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 21 }
    }
}

impl Default for RefinerSlice21 {
    fn default() -> Self {
        Self::new()
    }
}
