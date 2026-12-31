//! `WP-5e` text slice module `w5e_i52` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i52`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice52 {
    pub index: u32,
}

impl TextSlice52 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 52 }
    }
}

impl Default for TextSlice52 {
    fn default() -> Self {
        Self::new()
    }
}
