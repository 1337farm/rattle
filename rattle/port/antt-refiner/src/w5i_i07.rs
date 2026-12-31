//! `WP-5i` refiner slice module `w5i_i07` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i07`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice07 {
    pub index: u32,
}

impl RefinerSlice07 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 7 }
    }
}

impl Default for RefinerSlice07 {
    fn default() -> Self {
        Self::new()
    }
}
