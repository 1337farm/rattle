//! `WP-5j` tactic slice module `w5j_i22` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i22`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice22 {
    pub index: u32,
}

impl TacticSlice22 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 22 }
    }
}

impl Default for TacticSlice22 {
    fn default() -> Self {
        Self::new()
    }
}
