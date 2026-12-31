//! `WP-5e` text slice module `w5e_i43` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i43`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice43 {
    pub index: u32,
}

impl TextSlice43 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 43 }
    }
}

impl Default for TextSlice43 {
    fn default() -> Self {
        Self::new()
    }
}
