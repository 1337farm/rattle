//! `WP-5g` format slice module `w5g_i12` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i12`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice12 {
    pub index: u32,
}

impl FormatSlice12 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 12 }
    }
}

impl Default for FormatSlice12 {
    fn default() -> Self {
        Self::new()
    }
}
