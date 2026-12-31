//! `WP-5j` tactic slice module `w5j_i46` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i46`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice46 {
    pub index: u32,
}

impl TacticSlice46 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 46 }
    }
}

impl Default for TacticSlice46 {
    fn default() -> Self {
        Self::new()
    }
}
