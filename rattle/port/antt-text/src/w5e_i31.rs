//! `WP-5e` text slice module `w5e_i31` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i31`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice31 {
    pub index: u32,
}

impl TextSlice31 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 31 }
    }
}

impl Default for TextSlice31 {
    fn default() -> Self {
        Self::new()
    }
}
