//! `WP-5j` tactic slice module `w5j_i30` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i30`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice30 {
    pub index: u32,
}

impl TacticSlice30 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 30 }
    }
}

impl Default for TacticSlice30 {
    fn default() -> Self {
        Self::new()
    }
}
