//! `WP-5i` refiner slice module `w5i_i22` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i22`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice22 {
    pub index: u32,
}

impl RefinerSlice22 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 22 }
    }
}

impl Default for RefinerSlice22 {
    fn default() -> Self {
        Self::new()
    }
}
