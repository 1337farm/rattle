//! `WP-5i` refiner slice module `w5i_i53` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i53`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice53 {
    pub index: u32,
}

impl RefinerSlice53 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 53 }
    }
}

impl Default for RefinerSlice53 {
    fn default() -> Self {
        Self::new()
    }
}
