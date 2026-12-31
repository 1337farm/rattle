//! `WP-5g` format slice module `w5g_i09` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i09`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice09 {
    pub index: u32,
}

impl FormatSlice09 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 9 }
    }
}

impl Default for FormatSlice09 {
    fn default() -> Self {
        Self::new()
    }
}
