//! `WP-5j` tactic slice module `w5j_i42` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i42`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice42 {
    pub index: u32,
}

impl TacticSlice42 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 42 }
    }
}

impl Default for TacticSlice42 {
    fn default() -> Self {
        Self::new()
    }
}
