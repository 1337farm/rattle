//! `WP-5e` text slice module `w5e_i17` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i17`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice17 {
    pub index: u32,
}

impl TextSlice17 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 17 }
    }
}

impl Default for TextSlice17 {
    fn default() -> Self {
        Self::new()
    }
}
