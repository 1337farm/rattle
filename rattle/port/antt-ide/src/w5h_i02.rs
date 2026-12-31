//! `WP-5h` IDE slice module `w5h_i02` (pure-std, zero unsafe).

/// Slice descriptor for `w5h_i02`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice02 {
    pub index: u32,
}

impl IdeSlice02 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 2 }
    }
}

impl Default for IdeSlice02 {
    fn default() -> Self {
        Self::new()
    }
}
