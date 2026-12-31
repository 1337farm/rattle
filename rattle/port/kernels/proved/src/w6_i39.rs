//! `WP-6 T2` proved-kernel slice module `w6_i39` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i39`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice39 {
    pub index: u32,
}

impl ProvedKernelSlice39 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 39 }
    }
}

impl Default for ProvedKernelSlice39 {
    fn default() -> Self {
        Self::new()
    }
}
