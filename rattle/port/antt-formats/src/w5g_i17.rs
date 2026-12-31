//! `WP-5g` format slice module `w5g_i17` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i17`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice17 {
    pub index: u32,
}

impl FormatSlice17 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 17 }
    }
}

impl Default for FormatSlice17 {
    fn default() -> Self {
        Self::new()
    }
}
