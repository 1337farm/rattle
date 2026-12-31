//! `WP-5e` text slice module `w5e_i44` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i44`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice44 {
    pub index: u32,
}

impl TextSlice44 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 44 }
    }
}

impl Default for TextSlice44 {
    fn default() -> Self {
        Self::new()
    }
}
