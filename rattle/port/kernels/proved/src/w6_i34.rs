//! `WP-6 T2` proved-kernel slice module `w6_i34` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i34`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice34 {
    pub index: u32,
}

impl ProvedKernelSlice34 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 34 }
    }
}

impl Default for ProvedKernelSlice34 {
    fn default() -> Self {
        Self::new()
    }
}
