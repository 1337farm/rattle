//! `WP-5g` format slice module `w5g_i19` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i19`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice19 {
    pub index: u32,
}

impl FormatSlice19 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 19 }
    }
}

impl Default for FormatSlice19 {
    fn default() -> Self {
        Self::new()
    }
}
