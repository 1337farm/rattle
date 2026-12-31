//! `WP-5e` text slice module `w5e_i60` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i60`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice60 {
    pub index: u32,
}

impl TextSlice60 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 60 }
    }
}

impl Default for TextSlice60 {
    fn default() -> Self {
        Self::new()
    }
}
