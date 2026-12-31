//! `WP-5i` refiner slice module `w5i_i43` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i43`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice43 {
    pub index: u32,
}

impl RefinerSlice43 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 43 }
    }
}

impl Default for RefinerSlice43 {
    fn default() -> Self {
        Self::new()
    }
}
