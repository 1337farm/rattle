//! `WP-5j` tactic slice module `w5j_i43` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i43`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice43 {
    pub index: u32,
}

impl TacticSlice43 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 43 }
    }
}

impl Default for TacticSlice43 {
    fn default() -> Self {
        Self::new()
    }
}
