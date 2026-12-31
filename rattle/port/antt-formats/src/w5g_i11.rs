//! `WP-5g` format slice module `w5g_i11` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i11`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice11 {
    pub index: u32,
}

impl FormatSlice11 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 11 }
    }
}

impl Default for FormatSlice11 {
    fn default() -> Self {
        Self::new()
    }
}
