//! `WP-5g` format slice module `w5g_i26` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i26`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice26 {
    pub index: u32,
}

impl FormatSlice26 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 26 }
    }
}

impl Default for FormatSlice26 {
    fn default() -> Self {
        Self::new()
    }
}
