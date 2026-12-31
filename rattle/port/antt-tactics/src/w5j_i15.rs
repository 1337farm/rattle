//! `WP-5j` tactic slice module `w5j_i15` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i15`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice15 {
    pub index: u32,
}

impl TacticSlice15 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 15 }
    }
}

impl Default for TacticSlice15 {
    fn default() -> Self {
        Self::new()
    }
}
