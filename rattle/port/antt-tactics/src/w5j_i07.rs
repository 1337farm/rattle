//! `WP-5j` tactic slice module `w5j_i07` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i07`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice07 {
    pub index: u32,
}

impl TacticSlice07 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 7 }
    }
}

impl Default for TacticSlice07 {
    fn default() -> Self {
        Self::new()
    }
}
