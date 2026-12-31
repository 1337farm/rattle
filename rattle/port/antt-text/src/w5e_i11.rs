//! `WP-5e` text slice module `w5e_i11` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i11`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice11 {
    pub index: u32,
}

impl TextSlice11 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 11 }
    }
}

impl Default for TextSlice11 {
    fn default() -> Self {
        Self::new()
    }
}
