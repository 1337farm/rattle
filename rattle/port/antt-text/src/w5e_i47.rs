//! `WP-5e` text slice module `w5e_i47` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i47`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice47 {
    pub index: u32,
}

impl TextSlice47 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 47 }
    }
}

impl Default for TextSlice47 {
    fn default() -> Self {
        Self::new()
    }
}
