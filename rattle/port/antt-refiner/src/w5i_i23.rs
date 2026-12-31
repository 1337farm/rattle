//! `WP-5i` refiner slice module `w5i_i23` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i23`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice23 {
    pub index: u32,
}

impl RefinerSlice23 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 23 }
    }
}

impl Default for RefinerSlice23 {
    fn default() -> Self {
        Self::new()
    }
}
