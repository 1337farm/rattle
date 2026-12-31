//! `WP-5e` text slice module `w5e_i37` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i37`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice37 {
    pub index: u32,
}

impl TextSlice37 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 37 }
    }
}

impl Default for TextSlice37 {
    fn default() -> Self {
        Self::new()
    }
}
