//! `WP-6 T2` proved-kernel slice module `w6_i33` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i33`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice33 {
    pub index: u32,
}

impl ProvedKernelSlice33 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 33 }
    }
}

impl Default for ProvedKernelSlice33 {
    fn default() -> Self {
        Self::new()
    }
}
