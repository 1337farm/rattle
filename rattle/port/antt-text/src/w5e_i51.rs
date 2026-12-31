//! `WP-5e` text slice module `w5e_i51` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i51`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice51 {
    pub index: u32,
}

impl TextSlice51 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 51 }
    }
}

impl Default for TextSlice51 {
    fn default() -> Self {
        Self::new()
    }
}
