//! `WP-5i` refiner slice module `w5i_i42` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i42`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice42 {
    pub index: u32,
}

impl RefinerSlice42 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 42 }
    }
}

impl Default for RefinerSlice42 {
    fn default() -> Self {
        Self::new()
    }
}
