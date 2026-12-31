//! `WP-5e` text slice module `w5e_i59` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i59`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice59 {
    pub index: u32,
}

impl TextSlice59 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 59 }
    }
}

impl Default for TextSlice59 {
    fn default() -> Self {
        Self::new()
    }
}
