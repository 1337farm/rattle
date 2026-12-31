//! `WP-5j` tactic slice module `w5j_i16` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice16 {
    pub index: u32,
}

impl TacticSlice16 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 16 }
    }
}

impl Default for TacticSlice16 {
    fn default() -> Self {
        Self::new()
    }
}
