//! `WP-5i` refiner slice module `w5i_i26` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i26`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice26 {
    pub index: u32,
}

impl RefinerSlice26 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 26 }
    }
}

impl Default for RefinerSlice26 {
    fn default() -> Self {
        Self::new()
    }
}
