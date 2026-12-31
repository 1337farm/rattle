//! `WP-6 T2` proved-kernel slice module `w6_i37` (pure-std, zero unsafe).

/// Slice descriptor for `w6_i37`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice37 {
    pub index: u32,
}

impl ProvedKernelSlice37 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 37 }
    }
}

impl Default for ProvedKernelSlice37 {
    fn default() -> Self {
        Self::new()
    }
}
