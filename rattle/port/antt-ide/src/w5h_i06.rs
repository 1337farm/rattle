//! `WP-5h` IDE slice module `w5h_i06` (pure-std, zero unsafe).

/// Slice descriptor for `w5h_i06`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice06 {
    pub index: u32,
}

impl IdeSlice06 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 6 }
    }
}

impl Default for IdeSlice06 {
    fn default() -> Self {
        Self::new()
    }
}
