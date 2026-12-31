//! `WP-6 T2` proved-kernel slice module `w6_i24` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i24`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice24 {
    pub index: u32,
}

impl ProvedKernelSlice24 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 24 }
    }
}

impl Default for ProvedKernelSlice24 {
    fn default() -> Self {
        Self::new()
    }
}
