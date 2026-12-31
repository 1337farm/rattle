//! `WP-5g` format slice module `w5g_i24` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i24`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice24 {
    pub index: u32,
}

impl FormatSlice24 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 24 }
    }
}

impl Default for FormatSlice24 {
    fn default() -> Self {
        Self::new()
    }
}
