//! `WP-5i` refiner slice module `w5i_i06` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i06`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice06 {
    pub index: u32,
}

impl RefinerSlice06 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 6 }
    }
}

impl Default for RefinerSlice06 {
    fn default() -> Self {
        Self::new()
    }
}
