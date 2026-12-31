//! `WP-5i` refiner slice module `w5i_i10` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i10`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice10 {
    pub index: u32,
}

impl RefinerSlice10 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 10 }
    }
}

impl Default for RefinerSlice10 {
    fn default() -> Self {
        Self::new()
    }
}
