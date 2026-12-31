//! `WP-5i` refiner slice module `w5i_i47` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i47`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice47 {
    pub index: u32,
}

impl RefinerSlice47 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 47 }
    }
}

impl Default for RefinerSlice47 {
    fn default() -> Self {
        Self::new()
    }
}
