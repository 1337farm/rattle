//! `WP-5i` refiner slice module `w5i_i09` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i09`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice09 {
    pub index: u32,
}

impl RefinerSlice09 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 9 }
    }
}

impl Default for RefinerSlice09 {
    fn default() -> Self {
        Self::new()
    }
}
