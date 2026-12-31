//! `WP-5e` text slice module `w5e_i20` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i20`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice20 {
    pub index: u32,
}

impl TextSlice20 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 20 }
    }
}

impl Default for TextSlice20 {
    fn default() -> Self {
        Self::new()
    }
}
