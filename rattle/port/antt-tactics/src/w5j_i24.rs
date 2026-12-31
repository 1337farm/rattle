//! `WP-5j` tactic slice module `w5j_i24` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i24`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice24 {
    pub index: u32,
}

impl TacticSlice24 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 24 }
    }
}

impl Default for TacticSlice24 {
    fn default() -> Self {
        Self::new()
    }
}
