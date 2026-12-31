//! `WP-5e` text slice module `w5e_i38` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i38`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice38 {
    pub index: u32,
}

impl TextSlice38 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 38 }
    }
}

impl Default for TextSlice38 {
    fn default() -> Self {
        Self::new()
    }
}
