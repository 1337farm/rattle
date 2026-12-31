//! `WP-5e` text slice module `w5e_i26` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i26`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice26 {
    pub index: u32,
}

impl TextSlice26 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 26 }
    }
}

impl Default for TextSlice26 {
    fn default() -> Self {
        Self::new()
    }
}
