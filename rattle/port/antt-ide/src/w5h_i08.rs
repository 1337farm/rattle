//! `WP-5h` IDE slice module `w5h_i08` (pure-std, zero unsafe).

/// Slice descriptor for `w5h_i08`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice08 {
    pub index: u32,
}

impl IdeSlice08 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 8 }
    }
}

impl Default for IdeSlice08 {
    fn default() -> Self {
        Self::new()
    }
}
