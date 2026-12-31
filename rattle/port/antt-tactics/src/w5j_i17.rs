//! `WP-5j` tactic slice module `w5j_i17` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i17`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice17 {
    pub index: u32,
}

impl TacticSlice17 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 17 }
    }
}

impl Default for TacticSlice17 {
    fn default() -> Self {
        Self::new()
    }
}
