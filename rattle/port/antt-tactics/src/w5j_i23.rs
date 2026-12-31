//! `WP-5j` tactic slice module `w5j_i23` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i23`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice23 {
    pub index: u32,
}

impl TacticSlice23 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 23 }
    }
}

impl Default for TacticSlice23 {
    fn default() -> Self {
        Self::new()
    }
}
