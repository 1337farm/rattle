//! `WP-5h` IDE slice module `w5h_i04` (pure-std, zero unsafe).

/// Slice descriptor for `w5h_i04`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice04 {
    pub index: u32,
}

impl IdeSlice04 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 4 }
    }
}

impl Default for IdeSlice04 {
    fn default() -> Self {
        Self::new()
    }
}
