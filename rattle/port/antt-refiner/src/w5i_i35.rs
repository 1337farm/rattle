//! `WP-5i` refiner slice module `w5i_i35` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i35`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice35 {
    pub index: u32,
}

impl RefinerSlice35 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 35 }
    }
}

impl Default for RefinerSlice35 {
    fn default() -> Self {
        Self::new()
    }
}
