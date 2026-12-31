//! `WP-5e` text slice module `w5e_i53` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i53`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice53 {
    pub index: u32,
}

impl TextSlice53 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 53 }
    }
}

impl Default for TextSlice53 {
    fn default() -> Self {
        Self::new()
    }
}
