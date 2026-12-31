//! `WP-5j` tactic slice module `w5j_i36` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i36`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice36 {
    pub index: u32,
}

impl TacticSlice36 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 36 }
    }
}

impl Default for TacticSlice36 {
    fn default() -> Self {
        Self::new()
    }
}
