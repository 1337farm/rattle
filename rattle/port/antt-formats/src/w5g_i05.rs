//! `WP-5g` format slice module `w5g_i05` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i05`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice05 {
    pub index: u32,
}

impl FormatSlice05 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 5 }
    }
}

impl Default for FormatSlice05 {
    fn default() -> Self {
        Self::new()
    }
}
