//! `WP-5i` refiner slice module `w5i_i08` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i08`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice08 {
    pub index: u32,
}

impl RefinerSlice08 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 8 }
    }
}

impl Default for RefinerSlice08 {
    fn default() -> Self {
        Self::new()
    }
}
