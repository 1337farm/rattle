//! `WP-6 T2` proved-kernel slice module `w6_i25` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i25`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice25 {
    pub index: u32,
}

impl ProvedKernelSlice25 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 25 }
    }
}

impl Default for ProvedKernelSlice25 {
    fn default() -> Self {
        Self::new()
    }
}
