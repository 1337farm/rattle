//! `WP-5i` refiner slice module `w5i_i50` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i50`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice50 {
    pub index: u32,
}

impl RefinerSlice50 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 50 }
    }
}

impl Default for RefinerSlice50 {
    fn default() -> Self {
        Self::new()
    }
}
