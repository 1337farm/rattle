//! `WP-5i` refiner slice module `w5i_i04` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i04`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice04 {
    pub index: u32,
}

impl RefinerSlice04 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 4 }
    }
}

impl Default for RefinerSlice04 {
    fn default() -> Self {
        Self::new()
    }
}
