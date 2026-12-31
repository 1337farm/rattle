//! `WP-5j` tactic slice module `w5j_i26` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i26`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice26 {
    pub index: u32,
}

impl TacticSlice26 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 26 }
    }
}

impl Default for TacticSlice26 {
    fn default() -> Self {
        Self::new()
    }
}
