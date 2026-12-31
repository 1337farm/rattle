//! `WP-5j` tactic slice module `w5j_i35` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i35`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice35 {
    pub index: u32,
}

impl TacticSlice35 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 35 }
    }
}

impl Default for TacticSlice35 {
    fn default() -> Self {
        Self::new()
    }
}
