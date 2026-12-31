//! `WP-5h` IDE slice module `w5h_i05` (pure-std, zero unsafe).

/// Slice descriptor for `w5h_i05`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice05 {
    pub index: u32,
}

impl IdeSlice05 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 5 }
    }
}

impl Default for IdeSlice05 {
    fn default() -> Self {
        Self::new()
    }
}
