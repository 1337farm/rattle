//! `WP-5e` text slice module `w5e_i55` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i55`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice55 {
    pub index: u32,
}

impl TextSlice55 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 55 }
    }
}

impl Default for TextSlice55 {
    fn default() -> Self {
        Self::new()
    }
}
