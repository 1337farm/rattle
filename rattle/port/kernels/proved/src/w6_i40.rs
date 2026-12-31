//! `WP-6 T2` proved-kernel slice module `w6_i40` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i40`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice40 {
    pub index: u32,
}

impl ProvedKernelSlice40 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 40 }
    }
}

impl Default for ProvedKernelSlice40 {
    fn default() -> Self {
        Self::new()
    }
}
