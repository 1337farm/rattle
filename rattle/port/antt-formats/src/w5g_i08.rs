//! `WP-5g` format slice module `w5g_i08` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i08`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice08 {
    pub index: u32,
}

impl FormatSlice08 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 8 }
    }
}

impl Default for FormatSlice08 {
    fn default() -> Self {
        Self::new()
    }
}
