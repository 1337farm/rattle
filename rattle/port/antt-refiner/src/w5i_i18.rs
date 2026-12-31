//! `WP-5i` refiner slice module `w5i_i18` (pure-std, zero unsafe).

/// Slice descriptor for `w5i_i18`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefinerSlice18 {
    pub index: u32,
}

impl RefinerSlice18 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 18 }
    }
}

impl Default for RefinerSlice18 {
    fn default() -> Self {
        Self::new()
    }
}
