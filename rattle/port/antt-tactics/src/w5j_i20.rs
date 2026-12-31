//! `WP-5j` tactic slice module `w5j_i20` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i20`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice20 {
    pub index: u32,
}

impl TacticSlice20 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 20 }
    }
}

impl Default for TacticSlice20 {
    fn default() -> Self {
        Self::new()
    }
}
