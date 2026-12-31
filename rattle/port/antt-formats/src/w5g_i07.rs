//! `WP-5g` format slice module `w5g_i07` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i07`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice07 {
    pub index: u32,
}

impl FormatSlice07 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 7 }
    }
}

impl Default for FormatSlice07 {
    fn default() -> Self {
        Self::new()
    }
}
