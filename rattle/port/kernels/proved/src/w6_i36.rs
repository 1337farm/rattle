//! `WP-6 T2` proved-kernel slice module `w6_i36` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i36`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice36 {
    pub index: u32,
}

impl ProvedKernelSlice36 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 36 }
    }
}

impl Default for ProvedKernelSlice36 {
    fn default() -> Self {
        Self::new()
    }
}
