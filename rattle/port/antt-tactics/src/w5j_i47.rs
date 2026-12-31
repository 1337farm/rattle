//! `WP-5j` tactic slice module `w5j_i47` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i47`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice47 {
    pub index: u32,
}

impl TacticSlice47 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 47 }
    }
}

impl Default for TacticSlice47 {
    fn default() -> Self {
        Self::new()
    }
}
