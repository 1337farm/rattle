//! `WP-5i` refiner slice module `w5i_i55` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i55`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice55 {
    pub index: u32,
}

impl RefinerSlice55 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 55 }
    }
}

impl Default for RefinerSlice55 {
    fn default() -> Self {
        Self::new()
    }
}
