//! `WP-5e` text slice module `w5e_i25` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i25`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice25 {
    pub index: u32,
}

impl TextSlice25 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 25 }
    }
}

impl Default for TextSlice25 {
    fn default() -> Self {
        Self::new()
    }
}
