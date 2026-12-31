//! `WP-5i` refiner slice module `w5i_i36` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i36`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice36 {
    pub index: u32,
}

impl RefinerSlice36 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 36 }
    }
}

impl Default for RefinerSlice36 {
    fn default() -> Self {
        Self::new()
    }
}
