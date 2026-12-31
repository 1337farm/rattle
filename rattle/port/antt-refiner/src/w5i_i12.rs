//! `WP-5i` refiner slice module `w5i_i12` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i12`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice12 {
    pub index: u32,
}

impl RefinerSlice12 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 12 }
    }
}

impl Default for RefinerSlice12 {
    fn default() -> Self {
        Self::new()
    }
}
