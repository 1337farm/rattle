//! `WP-5i` refiner slice module `w5i_i13` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i13`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice13 {
    pub index: u32,
}

impl RefinerSlice13 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 13 }
    }
}

impl Default for RefinerSlice13 {
    fn default() -> Self {
        Self::new()
    }
}
