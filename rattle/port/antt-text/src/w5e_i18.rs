//! `WP-5e` text slice module `w5e_i18` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i18`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice18 {
    pub index: u32,
}

impl TextSlice18 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 18 }
    }
}

impl Default for TextSlice18 {
    fn default() -> Self {
        Self::new()
    }
}
