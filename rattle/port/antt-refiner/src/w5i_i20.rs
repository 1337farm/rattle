//! `WP-5i` refiner slice module `w5i_i20` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i20`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice20 {
    pub index: u32,
}

impl RefinerSlice20 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 20 }
    }
}

impl Default for RefinerSlice20 {
    fn default() -> Self {
        Self::new()
    }
}
