//! `WP-5e` text slice module `w5e_i08` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i08`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice08 {
    pub index: u32,
}

impl TextSlice08 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 8 }
    }
}

impl Default for TextSlice08 {
    fn default() -> Self {
        Self::new()
    }
}
