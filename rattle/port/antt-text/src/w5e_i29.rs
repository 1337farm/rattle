//! `WP-5e` text slice module `w5e_i29` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i29`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice29 {
    pub index: u32,
}

impl TextSlice29 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 29 }
    }
}

impl Default for TextSlice29 {
    fn default() -> Self {
        Self::new()
    }
}
