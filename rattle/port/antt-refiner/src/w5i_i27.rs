//! `WP-5i` refiner slice module `w5i_i27` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i27`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice27 {
    pub index: u32,
}

impl RefinerSlice27 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 27 }
    }
}

impl Default for RefinerSlice27 {
    fn default() -> Self {
        Self::new()
    }
}
