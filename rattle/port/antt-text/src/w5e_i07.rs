//! `WP-5e` text slice module `w5e_i07` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i07`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice07 {
    pub index: u32,
}

impl TextSlice07 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 7 }
    }
}

impl Default for TextSlice07 {
    fn default() -> Self {
        Self::new()
    }
}
