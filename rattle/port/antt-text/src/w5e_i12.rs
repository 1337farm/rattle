//! `WP-5e` text slice module `w5e_i12` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i12`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice12 {
    pub index: u32,
}

impl TextSlice12 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 12 }
    }
}

impl Default for TextSlice12 {
    fn default() -> Self {
        Self::new()
    }
}
