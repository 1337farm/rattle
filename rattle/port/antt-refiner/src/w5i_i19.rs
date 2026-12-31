//! `WP-5i` refiner slice module `w5i_i19` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i19`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice19 {
    pub index: u32,
}

impl RefinerSlice19 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 19 }
    }
}

impl Default for RefinerSlice19 {
    fn default() -> Self {
        Self::new()
    }
}
