//! `WP-5g` format slice module `w5g_i23` (pure-std, zero unsafe).

/// Slice descriptor for `w5g_i23`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice23 {
    pub index: u32,
}

impl FormatSlice23 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 23 }
    }
}

impl Default for FormatSlice23 {
    fn default() -> Self {
        Self::new()
    }
}
