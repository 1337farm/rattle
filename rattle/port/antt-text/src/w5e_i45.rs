//! `WP-5e` text slice module `w5e_i45` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i45`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice45 {
    pub index: u32,
}

impl TextSlice45 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 45 }
    }
}

impl Default for TextSlice45 {
    fn default() -> Self {
        Self::new()
    }
}
