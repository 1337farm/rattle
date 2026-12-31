//! `WP-5e` text slice module `w5e_i14` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i14`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice14 {
    pub index: u32,
}

impl TextSlice14 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 14 }
    }
}

impl Default for TextSlice14 {
    fn default() -> Self {
        Self::new()
    }
}
