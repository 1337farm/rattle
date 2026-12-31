//! `WP-5e` text slice module `w5e_i23` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i23`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice23 {
    pub index: u32,
}

impl TextSlice23 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 23 }
    }
}

impl Default for TextSlice23 {
    fn default() -> Self {
        Self::new()
    }
}
