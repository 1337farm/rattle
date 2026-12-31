//! `WP-5e` text slice module `w5e_i33` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i33`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice33 {
    pub index: u32,
}

impl TextSlice33 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 33 }
    }
}

impl Default for TextSlice33 {
    fn default() -> Self {
        Self::new()
    }
}
