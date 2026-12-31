//! `WP-5i` refiner slice module `w5i_i41` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i41`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice41 {
    pub index: u32,
}

impl RefinerSlice41 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 41 }
    }
}

impl Default for RefinerSlice41 {
    fn default() -> Self {
        Self::new()
    }
}
