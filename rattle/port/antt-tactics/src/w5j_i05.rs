//! `WP-5j` tactic slice module `w5j_i05` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i05`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice05 {
    pub index: u32,
}

impl TacticSlice05 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 5 }
    }
}

impl Default for TacticSlice05 {
    fn default() -> Self {
        Self::new()
    }
}
