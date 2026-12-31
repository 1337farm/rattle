//! `WP-5e` text slice module `w5e_i48` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i48`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice48 {
    pub index: u32,
}

impl TextSlice48 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 48 }
    }
}

impl Default for TextSlice48 {
    fn default() -> Self {
        Self::new()
    }
}
