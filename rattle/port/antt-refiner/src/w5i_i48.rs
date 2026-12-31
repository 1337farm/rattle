//! `WP-5i` refiner slice module `w5i_i48` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i48`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice48 {
    pub index: u32,
}

impl RefinerSlice48 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 48 }
    }
}

impl Default for RefinerSlice48 {
    fn default() -> Self {
        Self::new()
    }
}
