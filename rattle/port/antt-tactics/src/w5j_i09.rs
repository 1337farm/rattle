//! `WP-5j` tactic slice module `w5j_i09` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i09`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice09 {
    pub index: u32,
}

impl TacticSlice09 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 9 }
    }
}

impl Default for TacticSlice09 {
    fn default() -> Self {
        Self::new()
    }
}
