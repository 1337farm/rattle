//! `WP-5j` tactic slice module `w5j_i59` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i59`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice59 {
    pub index: u32,
}

impl TacticSlice59 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 59 }
    }
}

impl Default for TacticSlice59 {
    fn default() -> Self {
        Self::new()
    }
}
