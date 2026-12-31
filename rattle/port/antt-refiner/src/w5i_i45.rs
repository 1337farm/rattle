//! `WP-5i` refiner slice module `w5i_i45` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i45`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice45 {
    pub index: u32,
}

impl RefinerSlice45 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 45 }
    }
}

impl Default for RefinerSlice45 {
    fn default() -> Self {
        Self::new()
    }
}
