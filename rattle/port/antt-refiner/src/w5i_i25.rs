//! `WP-5i` refiner slice module `w5i_i25` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i25`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice25 {
    pub index: u32,
}

impl RefinerSlice25 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 25 }
    }
}

impl Default for RefinerSlice25 {
    fn default() -> Self {
        Self::new()
    }
}
