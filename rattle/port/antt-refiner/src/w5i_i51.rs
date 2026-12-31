//! `WP-5i` refiner slice module `w5i_i51` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i51`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice51 {
    pub index: u32,
}

impl RefinerSlice51 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 51 }
    }
}

impl Default for RefinerSlice51 {
    fn default() -> Self {
        Self::new()
    }
}
