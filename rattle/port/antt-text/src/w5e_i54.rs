//! `WP-5e` text slice module `w5e_i54` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i54`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice54 {
    pub index: u32,
}

impl TextSlice54 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 54 }
    }
}

impl Default for TextSlice54 {
    fn default() -> Self {
        Self::new()
    }
}
