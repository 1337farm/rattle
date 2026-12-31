//! `WP-5e` text slice module `w5e_i24` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i24`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice24 {
    pub index: u32,
}

impl TextSlice24 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 24 }
    }
}

impl Default for TextSlice24 {
    fn default() -> Self {
        Self::new()
    }
}
