//! `WP-5i` refiner slice module `w5i_i16` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice16 {
    pub index: u32,
}

impl RefinerSlice16 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 16 }
    }
}

impl Default for RefinerSlice16 {
    fn default() -> Self {
        Self::new()
    }
}
