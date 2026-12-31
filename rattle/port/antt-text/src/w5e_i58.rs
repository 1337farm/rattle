//! `WP-5e` text slice module `w5e_i58` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i58`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice58 {
    pub index: u32,
}

impl TextSlice58 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 58 }
    }
}

impl Default for TextSlice58 {
    fn default() -> Self {
        Self::new()
    }
}
