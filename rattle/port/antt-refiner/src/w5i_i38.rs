//! `WP-5i` refiner slice module `w5i_i38` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i38`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice38 {
    pub index: u32,
}

impl RefinerSlice38 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 38 }
    }
}

impl Default for RefinerSlice38 {
    fn default() -> Self {
        Self::new()
    }
}
