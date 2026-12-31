//! `WP-5i` refiner slice module `w5i_i34` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i34`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice34 {
    pub index: u32,
}

impl RefinerSlice34 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 34 }
    }
}

impl Default for RefinerSlice34 {
    fn default() -> Self {
        Self::new()
    }
}
