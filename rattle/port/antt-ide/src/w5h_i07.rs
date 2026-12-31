//! `WP-5h` IDE slice module `w5h_i07` (pure-std, zero unsafe).

/// Slice descriptor for `w5h_i07`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice07 {
    pub index: u32,
}

impl IdeSlice07 {
    /// Construct slice descriptor.
    pub const fn new() -> Self {
        Self { index: 7 }
    }
}

impl Default for IdeSlice07 {
    fn default() -> Self {
        Self::new()
    }
}
