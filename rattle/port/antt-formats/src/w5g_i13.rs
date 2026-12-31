//! `WP-5g` format slice module `w5g_i13` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i13`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice13 {
    pub index: u32,
}

impl FormatSlice13 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 13 }
    }
}

impl Default for FormatSlice13 {
    fn default() -> Self {
        Self::new()
    }
}
