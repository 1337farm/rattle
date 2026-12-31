//! `WP-5e` text slice module `w5e_i13` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i13`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice13 {
    pub index: u32,
}

impl TextSlice13 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 13 }
    }
}

impl Default for TextSlice13 {
    fn default() -> Self {
        Self::new()
    }
}
