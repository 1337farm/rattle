//! `WP-5j` tactic slice module `w5j_i44` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i44`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice44 {
    pub index: u32,
}

impl TacticSlice44 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 44 }
    }
}

impl Default for TacticSlice44 {
    fn default() -> Self {
        Self::new()
    }
}
