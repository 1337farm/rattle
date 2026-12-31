//! `WP-5g` format slice module `w5g_i25` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i25`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice25 {
    pub index: u32,
}

impl FormatSlice25 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 25 }
    }
}

impl Default for FormatSlice25 {
    fn default() -> Self {
        Self::new()
    }
}
