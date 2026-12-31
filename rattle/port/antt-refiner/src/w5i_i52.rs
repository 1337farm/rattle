//! `WP-5i` refiner slice module `w5i_i52` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i52`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice52 {
    pub index: u32,
}

impl RefinerSlice52 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 52 }
    }
}

impl Default for RefinerSlice52 {
    fn default() -> Self {
        Self::new()
    }
}
