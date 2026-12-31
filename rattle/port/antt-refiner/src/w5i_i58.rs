//! `WP-5i` refiner slice module `w5i_i58` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i58`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice58 {
    pub index: u32,
}

impl RefinerSlice58 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 58 }
    }
}

impl Default for RefinerSlice58 {
    fn default() -> Self {
        Self::new()
    }
}
