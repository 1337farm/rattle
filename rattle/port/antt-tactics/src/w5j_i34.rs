//! `WP-5j` tactic slice module `w5j_i34` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i34`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice34 {
    pub index: u32,
}

impl TacticSlice34 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 34 }
    }
}

impl Default for TacticSlice34 {
    fn default() -> Self {
        Self::new()
    }
}
