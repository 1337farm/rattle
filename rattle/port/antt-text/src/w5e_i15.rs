//! `WP-5e` text slice module `w5e_i15` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i15`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice15 {
    pub index: u32,
}

impl TextSlice15 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 15 }
    }
}

impl Default for TextSlice15 {
    fn default() -> Self {
        Self::new()
    }
}
