//! `WP-5i` refiner slice module `w5i_i46` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i46`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice46 {
    pub index: u32,
}

impl RefinerSlice46 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 46 }
    }
}

impl Default for RefinerSlice46 {
    fn default() -> Self {
        Self::new()
    }
}
