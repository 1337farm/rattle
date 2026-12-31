//! `WP-5j` tactic slice module `w5j_i53` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i53`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice53 {
    pub index: u32,
}

impl TacticSlice53 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 53 }
    }
}

impl Default for TacticSlice53 {
    fn default() -> Self {
        Self::new()
    }
}
