//! `WP-5j` tactic slice module `w5j_i33` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i33`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice33 {
    pub index: u32,
}

impl TacticSlice33 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 33 }
    }
}

impl Default for TacticSlice33 {
    fn default() -> Self {
        Self::new()
    }
}
