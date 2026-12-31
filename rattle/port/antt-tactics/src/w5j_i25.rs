//! `WP-5j` tactic slice module `w5j_i25` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i25`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice25 {
    pub index: u32,
}

impl TacticSlice25 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 25 }
    }
}

impl Default for TacticSlice25 {
    fn default() -> Self {
        Self::new()
    }
}
