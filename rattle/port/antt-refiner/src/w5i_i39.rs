//! `WP-5i` refiner slice module `w5i_i39` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i39`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice39 {
    pub index: u32,
}

impl RefinerSlice39 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 39 }
    }
}

impl Default for RefinerSlice39 {
    fn default() -> Self {
        Self::new()
    }
}
