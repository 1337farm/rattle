//! `WP-5j` tactic slice module `w5j_i06` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i06`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice06 {
    pub index: u32,
}

impl TacticSlice06 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 6 }
    }
}

impl Default for TacticSlice06 {
    fn default() -> Self {
        Self::new()
    }
}
