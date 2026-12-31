//! `WP-5j` tactic slice module `w5j_i39` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i39`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice39 {
    pub index: u32,
}

impl TacticSlice39 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 39 }
    }
}

impl Default for TacticSlice39 {
    fn default() -> Self {
        Self::new()
    }
}
