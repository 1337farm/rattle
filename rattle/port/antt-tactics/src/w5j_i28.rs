//! `WP-5j` tactic slice module `w5j_i28` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i28`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice28 {
    pub index: u32,
}

impl TacticSlice28 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 28 }
    }
}

impl Default for TacticSlice28 {
    fn default() -> Self {
        Self::new()
    }
}
