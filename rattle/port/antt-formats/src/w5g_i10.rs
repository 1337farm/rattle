//! `WP-5g` format slice module `w5g_i10` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i10`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice10 {
    pub index: u32,
}

impl FormatSlice10 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 10 }
    }
}

impl Default for FormatSlice10 {
    fn default() -> Self {
        Self::new()
    }
}
