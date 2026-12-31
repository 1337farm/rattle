//! `WP-5j` tactic slice module `w5j_i38` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i38`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice38 {
    pub index: u32,
}

impl TacticSlice38 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 38 }
    }
}

impl Default for TacticSlice38 {
    fn default() -> Self {
        Self::new()
    }
}
