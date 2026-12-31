//! `WP-5j` tactic slice module `w5j_i21` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice21 {
    pub index: u32,
}

impl TacticSlice21 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 21 }
    }
}

impl Default for TacticSlice21 {
    fn default() -> Self {
        Self::new()
    }
}
