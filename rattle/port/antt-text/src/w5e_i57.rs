//! `WP-5e` text slice module `w5e_i57` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i57`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice57 {
    pub index: u32,
}

impl TextSlice57 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 57 }
    }
}

impl Default for TextSlice57 {
    fn default() -> Self {
        Self::new()
    }
}
