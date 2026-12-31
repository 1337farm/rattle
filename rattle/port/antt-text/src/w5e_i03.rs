//! `WP-5e` text slice module `w5e_i03` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i03`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice03 {
    pub index: u32,
}

impl TextSlice03 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 3 }
    }
}

impl Default for TextSlice03 {
    fn default() -> Self {
        Self::new()
    }
}
