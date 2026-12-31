//! `WP-5j` tactic slice module `w5j_i29` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i29`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice29 {
    pub index: u32,
}

impl TacticSlice29 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 29 }
    }
}

impl Default for TacticSlice29 {
    fn default() -> Self {
        Self::new()
    }
}
