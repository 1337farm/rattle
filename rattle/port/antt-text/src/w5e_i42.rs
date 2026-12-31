//! `WP-5e` text slice module `w5e_i42` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i42`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice42 {
    pub index: u32,
}

impl TextSlice42 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 42 }
    }
}

impl Default for TextSlice42 {
    fn default() -> Self {
        Self::new()
    }
}
