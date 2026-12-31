//! `WP-6 T2` proved-kernel slice module `w6_i27` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i27`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice27 {
    pub index: u32,
}

impl ProvedKernelSlice27 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 27 }
    }
}

impl Default for ProvedKernelSlice27 {
    fn default() -> Self {
        Self::new()
    }
}
