//! `WP-5g` format slice module `w5g_i20` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i20`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice20 {
    pub index: u32,
}

impl FormatSlice20 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 20 }
    }
}

impl Default for FormatSlice20 {
    fn default() -> Self {
        Self::new()
    }
}
