//! `WP-5i` refiner slice module `w5i_i17` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i17`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice17 {
    pub index: u32,
}

impl RefinerSlice17 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 17 }
    }
}

impl Default for RefinerSlice17 {
    fn default() -> Self {
        Self::new()
    }
}
