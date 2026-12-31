//! `WP-5h` IDE slice module `w5h_i09` (pure-std, zero unsafe).

/// Slice descriptor for `w5h_i09`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice09 {
    pub index: u32,
}

impl IdeSlice09 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 9 }
    }
}

impl Default for IdeSlice09 {
    fn default() -> Self {
        Self::new()
    }
}
