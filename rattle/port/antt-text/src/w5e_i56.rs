//! `WP-5e` text slice module `w5e_i56` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i56`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice56 {
    pub index: u32,
}

impl TextSlice56 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 56 }
    }
}

impl Default for TextSlice56 {
    fn default() -> Self {
        Self::new()
    }
}
