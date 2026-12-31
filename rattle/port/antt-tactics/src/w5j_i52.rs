//! `WP-5j` tactic slice module `w5j_i52` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i52`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice52 {
    pub index: u32,
}

impl TacticSlice52 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 52 }
    }
}

impl Default for TacticSlice52 {
    fn default() -> Self {
        Self::new()
    }
}
