//! `WP-5e` text slice module `w5e_i46` (pure-std, zero unsafe).

/// Slice descriptor for `w5e_i46`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSlice46 {
    pub index: u32,
}

impl TextSlice46 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 46 }
    }
}

impl Default for TextSlice46 {
    fn default() -> Self {
        Self::new()
    }
}
