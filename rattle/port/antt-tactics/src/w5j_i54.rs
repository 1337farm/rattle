//! `WP-5j` tactic slice module `w5j_i54` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i54`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice54 {
    pub index: u32,
}

impl TacticSlice54 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 54 }
    }
}

impl Default for TacticSlice54 {
    fn default() -> Self {
        Self::new()
    }
}
