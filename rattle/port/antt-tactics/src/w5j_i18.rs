//! `WP-5j` tactic slice module `w5j_i18` (pure-std, zero unsafe).

/// Slice descriptor for `w5j_i18`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice18 {
    pub index: u32,
}

impl TacticSlice18 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 18 }
    }
}

impl Default for TacticSlice18 {
    fn default() -> Self {
        Self::new()
    }
}
