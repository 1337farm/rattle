//! `WP-5e` text slice module `w5e_i06` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i06`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice06 {
    pub index: u32,
}

impl TextSlice06 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 6 }
    }
}

impl Default for TextSlice06 {
    fn default() -> Self {
        Self::new()
    }
}
