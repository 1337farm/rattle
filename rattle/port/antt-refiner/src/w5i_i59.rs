//! `WP-5i` refiner slice module `w5i_i59` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i59`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice59 {
    pub index: u32,
}

impl RefinerSlice59 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 59 }
    }
}

impl Default for RefinerSlice59 {
    fn default() -> Self {
        Self::new()
    }
}
