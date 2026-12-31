//! `WP-5i` refiner slice module `w5i_i11` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i11`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice11 {
    pub index: u32,
}

impl RefinerSlice11 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 11 }
    }
}

impl Default for RefinerSlice11 {
    fn default() -> Self {
        Self::new()
    }
}
