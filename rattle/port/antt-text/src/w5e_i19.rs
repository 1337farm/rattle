//! `WP-5e` text slice module `w5e_i19` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i19`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice19 {
    pub index: u32,
}

impl TextSlice19 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 19 }
    }
}

impl Default for TextSlice19 {
    fn default() -> Self {
        Self::new()
    }
}
