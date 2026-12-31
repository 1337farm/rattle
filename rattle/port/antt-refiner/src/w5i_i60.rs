//! `WP-5i` refiner slice module `w5i_i60` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i60`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice60 {
    pub index: u32,
}

impl RefinerSlice60 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 60 }
    }
}

impl Default for RefinerSlice60 {
    fn default() -> Self {
        Self::new()
    }
}
