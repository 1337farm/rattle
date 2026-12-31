//! `WP-5e` text slice module `w5e_i05` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i05`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice05 {
    pub index: u32,
}

impl TextSlice05 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 5 }
    }
}

impl Default for TextSlice05 {
    fn default() -> Self {
        Self::new()
    }
}
