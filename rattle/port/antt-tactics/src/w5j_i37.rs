//! `WP-5j` tactic slice module `w5j_i37` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i37`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice37 {
    pub index: u32,
}

impl TacticSlice37 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 37 }
    }
}

impl Default for TacticSlice37 {
    fn default() -> Self {
        Self::new()
    }
}
