//! `WP-5j` tactic slice module `w5j_i49` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i49`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice49 {
    pub index: u32,
}

impl TacticSlice49 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 49 }
    }
}

impl Default for TacticSlice49 {
    fn default() -> Self {
        Self::new()
    }
}
