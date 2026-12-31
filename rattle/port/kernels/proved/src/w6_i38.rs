//! `WP-6 T2` proved-kernel slice module `w6_i38` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i38`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice38 {
    pub index: u32,
}

impl ProvedKernelSlice38 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 38 }
    }
}

impl Default for ProvedKernelSlice38 {
    fn default() -> Self {
        Self::new()
    }
}
