//! `WP-5j` tactic slice module `w5j_i50` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i50`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice50 {
    pub index: u32,
}

impl TacticSlice50 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 50 }
    }
}

impl Default for TacticSlice50 {
    fn default() -> Self {
        Self::new()
    }
}
