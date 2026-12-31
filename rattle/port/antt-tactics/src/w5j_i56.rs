//! `WP-5j` tactic slice module `w5j_i56` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i56`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice56 {
    pub index: u32,
}

impl TacticSlice56 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 56 }
    }
}

impl Default for TacticSlice56 {
    fn default() -> Self {
        Self::new()
    }
}
