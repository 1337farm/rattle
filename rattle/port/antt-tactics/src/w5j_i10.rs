//! `WP-5j` tactic slice module `w5j_i10` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i10`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice10 {
    pub index: u32,
}

impl TacticSlice10 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 10 }
    }
}

impl Default for TacticSlice10 {
    fn default() -> Self {
        Self::new()
    }
}
