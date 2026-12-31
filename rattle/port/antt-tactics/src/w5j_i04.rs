//! `WP-5j` tactic slice module `w5j_i04` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i04`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice04 {
    pub index: u32,
}

impl TacticSlice04 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 4 }
    }
}

impl Default for TacticSlice04 {
    fn default() -> Self {
        Self::new()
    }
}
