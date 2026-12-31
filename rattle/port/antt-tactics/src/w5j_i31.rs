//! `WP-5j` tactic slice module `w5j_i31` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i31`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice31 {
    pub index: u32,
}

impl TacticSlice31 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 31 }
    }
}

impl Default for TacticSlice31 {
    fn default() -> Self {
        Self::new()
    }
}
