//! `WP-5i` refiner slice module `w5i_i56` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i56`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice56 {
    pub index: u32,
}

impl RefinerSlice56 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 56 }
    }
}

impl Default for RefinerSlice56 {
    fn default() -> Self {
        Self::new()
    }
}
