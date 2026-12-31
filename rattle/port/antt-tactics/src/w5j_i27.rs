//! `WP-5j` tactic slice module `w5j_i27` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i27`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice27 {
    pub index: u32,
}

impl TacticSlice27 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 27 }
    }
}

impl Default for TacticSlice27 {
    fn default() -> Self {
        Self::new()
    }
}
