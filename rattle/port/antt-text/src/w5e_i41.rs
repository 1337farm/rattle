//! `WP-5e` text slice module `w5e_i41` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i41`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice41 {
    pub index: u32,
}

impl TextSlice41 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 41 }
    }
}

impl Default for TextSlice41 {
    fn default() -> Self {
        Self::new()
    }
}
