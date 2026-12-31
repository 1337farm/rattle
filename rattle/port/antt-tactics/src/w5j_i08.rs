//! `WP-5j` tactic slice module `w5j_i08` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i08`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice08 {
    pub index: u32,
}

impl TacticSlice08 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 8 }
    }
}

impl Default for TacticSlice08 {
    fn default() -> Self {
        Self::new()
    }
}
