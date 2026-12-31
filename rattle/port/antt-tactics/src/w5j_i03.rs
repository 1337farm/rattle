//! `WP-5j` tactic slice module `w5j_i03` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i03`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice03 {
    pub index: u32,
}

impl TacticSlice03 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 3 }
    }
}

impl Default for TacticSlice03 {
    fn default() -> Self {
        Self::new()
    }
}
