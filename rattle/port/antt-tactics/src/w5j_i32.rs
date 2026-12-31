//! `WP-5j` tactic slice module `w5j_i32` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i32`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice32 {
    pub index: u32,
}

impl TacticSlice32 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 32 }
    }
}

impl Default for TacticSlice32 {
    fn default() -> Self {
        Self::new()
    }
}
