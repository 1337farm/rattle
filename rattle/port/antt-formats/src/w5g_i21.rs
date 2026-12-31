//! `WP-5g` format slice module `w5g_i21` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice21 {
    pub index: u32,
}

impl FormatSlice21 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 21 }
    }
}

impl Default for FormatSlice21 {
    fn default() -> Self {
        Self::new()
    }
}
