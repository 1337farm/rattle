//! `WP-5j` tactic slice module `w5j_i45` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i45`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice45 {
    pub index: u32,
}

impl TacticSlice45 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 45 }
    }
}

impl Default for TacticSlice45 {
    fn default() -> Self {
        Self::new()
    }
}
