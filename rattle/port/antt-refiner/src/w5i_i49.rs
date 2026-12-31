//! `WP-5i` refiner slice module `w5i_i49` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i49`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice49 {
    pub index: u32,
}

impl RefinerSlice49 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 49 }
    }
}

impl Default for RefinerSlice49 {
    fn default() -> Self {
        Self::new()
    }
}
