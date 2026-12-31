//! `WP-5i` refiner slice module `w5i_i37` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i37`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice37 {
    pub index: u32,
}

impl RefinerSlice37 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 37 }
    }
}

impl Default for RefinerSlice37 {
    fn default() -> Self {
        Self::new()
    }
}
