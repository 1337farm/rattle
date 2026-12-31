//! `WP-5i` refiner slice module `w5i_i05` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i05`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice05 {
    pub index: u32,
}

impl RefinerSlice05 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 5 }
    }
}

impl Default for RefinerSlice05 {
    fn default() -> Self {
        Self::new()
    }
}
