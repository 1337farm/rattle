//! `WP-5j` tactic slice module `w5j_i57` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i57`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice57 {
    pub index: u32,
}

impl TacticSlice57 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 57 }
    }
}

impl Default for TacticSlice57 {
    fn default() -> Self {
        Self::new()
    }
}
