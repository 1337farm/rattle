//! `WP-5j` tactic slice module `w5j_i60` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i60`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice60 {
    pub index: u32,
}

impl TacticSlice60 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 60 }
    }
}

impl Default for TacticSlice60 {
    fn default() -> Self {
        Self::new()
    }
}
