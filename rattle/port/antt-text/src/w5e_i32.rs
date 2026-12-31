//! `WP-5e` text slice module `w5e_i32` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i32`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice32 {
    pub index: u32,
}

impl TextSlice32 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 32 }
    }
}

impl Default for TextSlice32 {
    fn default() -> Self {
        Self::new()
    }
}
