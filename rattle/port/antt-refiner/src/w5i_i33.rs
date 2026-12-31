//! `WP-5i` refiner slice module `w5i_i33` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i33`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice33 {
    pub index: u32,
}

impl RefinerSlice33 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 33 }
    }
}

impl Default for RefinerSlice33 {
    fn default() -> Self {
        Self::new()
    }
}
