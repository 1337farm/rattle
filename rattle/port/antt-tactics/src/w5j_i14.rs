//! `WP-5j` tactic slice module `w5j_i14` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i14`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice14 {
    pub index: u32,
}

impl TacticSlice14 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 14 }
    }
}

impl Default for TacticSlice14 {
    fn default() -> Self {
        Self::new()
    }
}
