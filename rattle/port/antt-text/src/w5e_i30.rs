//! `WP-5e` text slice module `w5e_i30` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i30`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice30 {
    pub index: u32,
}

impl TextSlice30 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 30 }
    }
}

impl Default for TextSlice30 {
    fn default() -> Self {
        Self::new()
    }
}
