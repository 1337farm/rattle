//! `WP-5i` refiner slice module `w5i_i40` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i40`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice40 {
    pub index: u32,
}

impl RefinerSlice40 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 40 }
    }
}

impl Default for RefinerSlice40 {
    fn default() -> Self {
        Self::new()
    }
}
