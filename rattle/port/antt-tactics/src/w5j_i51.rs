//! `WP-5j` tactic slice module `w5j_i51` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i51`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice51 {
    pub index: u32,
}

impl TacticSlice51 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 51 }
    }
}

impl Default for TacticSlice51 {
    fn default() -> Self {
        Self::new()
    }
}
