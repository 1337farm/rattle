//! `WP-5e` text slice module `w5e_i39` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i39`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice39 {
    pub index: u32,
}

impl TextSlice39 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 39 }
    }
}

impl Default for TextSlice39 {
    fn default() -> Self {
        Self::new()
    }
}
