//! `WP-5e` text slice module `w5e_i09` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i09`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice09 {
    pub index: u32,
}

impl TextSlice09 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 9 }
    }
}

impl Default for TextSlice09 {
    fn default() -> Self {
        Self::new()
    }
}
