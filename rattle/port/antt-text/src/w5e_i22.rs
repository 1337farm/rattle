//! `WP-5e` text slice module `w5e_i22` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i22`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice22 {
    pub index: u32,
}

impl TextSlice22 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 22 }
    }
}

impl Default for TextSlice22 {
    fn default() -> Self {
        Self::new()
    }
}
