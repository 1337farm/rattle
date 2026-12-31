//! `WP-6 T2` proved-kernel slice module `w6_i32` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i32`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice32 {
    pub index: u32,
}

impl ProvedKernelSlice32 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 32 }
    }
}

impl Default for ProvedKernelSlice32 {
    fn default() -> Self {
        Self::new()
    }
}
