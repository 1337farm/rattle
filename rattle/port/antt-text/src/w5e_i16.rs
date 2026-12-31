//! `WP-5e` text slice module `w5e_i16` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice16 {
    pub index: u32,
}

impl TextSlice16 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 16 }
    }
}

impl Default for TextSlice16 {
    fn default() -> Self {
        Self::new()
    }
}
