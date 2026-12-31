//! `WP-6 T2` proved-kernel slice module `w6_i26` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i26`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice26 {
    pub index: u32,
}

impl ProvedKernelSlice26 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 26 }
    }
}

impl Default for ProvedKernelSlice26 {
    fn default() -> Self {
        Self::new()
    }
}
