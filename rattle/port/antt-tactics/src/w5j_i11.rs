//! `WP-5j` tactic slice module `w5j_i11` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i11`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice11 {
    pub index: u32,
}

impl TacticSlice11 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 11 }
    }
}

impl Default for TacticSlice11 {
    fn default() -> Self {
        Self::new()
    }
}
