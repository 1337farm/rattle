//! `WP-5i` refiner slice module `w5i_i30` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i30`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice30 {
    pub index: u32,
}

impl RefinerSlice30 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 30 }
    }
}

impl Default for RefinerSlice30 {
    fn default() -> Self {
        Self::new()
    }
}
