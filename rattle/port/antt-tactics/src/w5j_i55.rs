//! `WP-5j` tactic slice module `w5j_i55` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i55`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice55 {
    pub index: u32,
}

impl TacticSlice55 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 55 }
    }
}

impl Default for TacticSlice55 {
    fn default() -> Self {
        Self::new()
    }
}
