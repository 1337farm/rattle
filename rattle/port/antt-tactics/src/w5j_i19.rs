//! `WP-5j` tactic slice module `w5j_i19` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i19`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice19 {
    pub index: u32,
}

impl TacticSlice19 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 19 }
    }
}

impl Default for TacticSlice19 {
    fn default() -> Self {
        Self::new()
    }
}
