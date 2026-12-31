//! `WP-6 T2` proved-kernel slice module `w6_i30` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i30`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice30 {
    pub index: u32,
}

impl ProvedKernelSlice30 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 30 }
    }
}

impl Default for ProvedKernelSlice30 {
    fn default() -> Self {
        Self::new()
    }
}
