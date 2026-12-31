//! `WP-5e` text slice module `w5e_i27` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i27`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice27 {
    pub index: u32,
}

impl TextSlice27 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 27 }
    }
}

impl Default for TextSlice27 {
    fn default() -> Self {
        Self::new()
    }
}
