//! `WP-5g` format slice module `w5g_i16` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice16 {
    pub index: u32,
}

impl FormatSlice16 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 16 }
    }
}

impl Default for FormatSlice16 {
    fn default() -> Self {
        Self::new()
    }
}
