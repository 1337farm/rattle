//! `WP-5g` format slice module `w5g_i22` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i22`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice22 {
    pub index: u32,
}

impl FormatSlice22 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 22 }
    }
}

impl Default for FormatSlice22 {
    fn default() -> Self {
        Self::new()
    }
}
