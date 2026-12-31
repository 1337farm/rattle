//! `WP-5j` tactic slice module `w5j_i41` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i41`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice41 {
    pub index: u32,
}

impl TacticSlice41 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 41 }
    }
}

impl Default for TacticSlice41 {
    fn default() -> Self {
        Self::new()
    }
}
