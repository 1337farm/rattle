//! `WP-5e` text slice module `w5e_i50` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i50`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice50 {
    pub index: u32,
}

impl TextSlice50 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 50 }
    }
}

impl Default for TextSlice50 {
    fn default() -> Self {
        Self::new()
    }
}
