//! `WP-5i` refiner slice module `w5i_i31` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i31`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice31 {
    pub index: u32,
}

impl RefinerSlice31 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 31 }
    }
}

impl Default for RefinerSlice31 {
    fn default() -> Self {
        Self::new()
    }
}
