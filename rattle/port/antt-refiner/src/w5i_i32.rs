//! `WP-5i` refiner slice module `w5i_i32` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i32`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice32 {
    pub index: u32,
}

impl RefinerSlice32 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 32 }
    }
}

impl Default for RefinerSlice32 {
    fn default() -> Self {
        Self::new()
    }
}
