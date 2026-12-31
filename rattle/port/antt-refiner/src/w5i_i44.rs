//! `WP-5i` refiner slice module `w5i_i44` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i44`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice44 {
    pub index: u32,
}

impl RefinerSlice44 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 44 }
    }
}

impl Default for RefinerSlice44 {
    fn default() -> Self {
        Self::new()
    }
}
