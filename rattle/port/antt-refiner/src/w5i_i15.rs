//! `WP-5i` refiner slice module `w5i_i15` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i15`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice15 {
    pub index: u32,
}

impl RefinerSlice15 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 15 }
    }
}

impl Default for RefinerSlice15 {
    fn default() -> Self {
        Self::new()
    }
}
