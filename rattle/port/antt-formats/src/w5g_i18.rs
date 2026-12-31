//! `WP-5g` format slice module `w5g_i18` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i18`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice18 {
    pub index: u32,
}

impl FormatSlice18 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 18 }
    }
}

impl Default for FormatSlice18 {
    fn default() -> Self {
        Self::new()
    }
}
