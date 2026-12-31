//! `WP-5j` tactic slice module `w5j_i58` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i58`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice58 {
    pub index: u32,
}

impl TacticSlice58 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 58 }
    }
}

impl Default for TacticSlice58 {
    fn default() -> Self {
        Self::new()
    }
}
