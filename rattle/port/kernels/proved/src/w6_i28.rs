//! `WP-6 T2` proved-kernel slice module `w6_i28` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i28`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice28 {
    pub index: u32,
}

impl ProvedKernelSlice28 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 28 }
    }
}

impl Default for ProvedKernelSlice28 {
    fn default() -> Self {
        Self::new()
    }
}
