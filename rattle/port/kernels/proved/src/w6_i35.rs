//! `WP-6 T2` proved-kernel slice module `w6_i35` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i35`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice35 {
    pub index: u32,
}

impl ProvedKernelSlice35 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 35 }
    }
}

impl Default for ProvedKernelSlice35 {
    fn default() -> Self {
        Self::new()
    }
}
