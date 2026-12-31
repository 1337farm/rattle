//! `WP-5g` format slice module `w5g_i06` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i06`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice06 {
    pub index: u32,
}

impl FormatSlice06 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 6 }
    }
}

impl Default for FormatSlice06 {
    fn default() -> Self {
        Self::new()
    }
}
