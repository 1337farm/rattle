//! `WP-5g` format slice module `w5g_i14` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i14`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice14 {
    pub index: u32,
}

impl FormatSlice14 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 14 }
    }
}

impl Default for FormatSlice14 {
    fn default() -> Self {
        Self::new()
    }
}
