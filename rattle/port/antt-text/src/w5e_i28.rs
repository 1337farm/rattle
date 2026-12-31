//! `WP-5e` text slice module `w5e_i28` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i28`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice28 {
    pub index: u32,
}

impl TextSlice28 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 28 }
    }
}

impl Default for TextSlice28 {
    fn default() -> Self {
        Self::new()
    }
}
