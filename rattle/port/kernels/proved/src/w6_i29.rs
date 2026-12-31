//! `WP-6 T2` proved-kernel slice module `w6_i29` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i29`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice29 {
    pub index: u32,
}

impl ProvedKernelSlice29 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 29 }
    }
}

impl Default for ProvedKernelSlice29 {
    fn default() -> Self {
        Self::new()
    }
}
