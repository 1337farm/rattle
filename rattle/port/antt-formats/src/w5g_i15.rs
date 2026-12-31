//! `WP-5g` format slice module `w5g_i15` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i15`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice15 {
    pub index: u32,
}

impl FormatSlice15 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 15 }
    }
}

impl Default for FormatSlice15 {
    fn default() -> Self {
        Self::new()
    }
}
