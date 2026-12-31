//! `WP-5e` text slice module `w5e_i10` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i10`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice10 {
    pub index: u32,
}

impl TextSlice10 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 10 }
    }
}

impl Default for TextSlice10 {
    fn default() -> Self {
        Self::new()
    }
}
