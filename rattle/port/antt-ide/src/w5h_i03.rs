//! `WP-5h` IDE slice module `w5h_i03` (pure-std, zero unsafe).

/// Slice descriptor for `w5h_i03`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice03 {
    pub index: u32,
}

impl IdeSlice03 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 3 }
    }
}

impl Default for IdeSlice03 {
    fn default() -> Self {
        Self::new()
    }
}
