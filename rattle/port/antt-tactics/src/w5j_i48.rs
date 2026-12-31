//! `WP-5j` tactic slice module `w5j_i48` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i48`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice48 {
    pub index: u32,
}

impl TacticSlice48 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 48 }
    }
}

impl Default for TacticSlice48 {
    fn default() -> Self {
        Self::new()
    }
}
