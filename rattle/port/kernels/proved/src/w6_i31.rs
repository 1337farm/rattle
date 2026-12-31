//! `WP-6 T2` proved-kernel slice module `w6_i31` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i31`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice31 {
    pub index: u32,
}

impl ProvedKernelSlice31 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 31 }
    }
}

impl Default for ProvedKernelSlice31 {
    fn default() -> Self {
        Self::new()
    }
}
