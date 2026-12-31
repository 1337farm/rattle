//! `WP-5j` tactic slice module `w5j_i12` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i12`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice12 {
    pub index: u32,
}

impl TacticSlice12 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 12 }
    }
}

impl Default for TacticSlice12 {
    fn default() -> Self {
        Self::new()
    }
}
