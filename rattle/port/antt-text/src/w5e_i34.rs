//! `WP-5e` text slice module `w5e_i34` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i34`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice34 {
    pub index: u32,
}

impl TextSlice34 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 34 }
    }
}

impl Default for TextSlice34 {
    fn default() -> Self {
        Self::new()
    }
}
