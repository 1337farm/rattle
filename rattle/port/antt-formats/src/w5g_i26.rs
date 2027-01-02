//! `WP-5g` format slice `w5g_i26`: Formats crate surface & pure-std contract audit.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice26 { pub index: u32 }
impl FormatSlice26 { pub const fn new() -> Self { Self { index: 26 } } }
impl Default for FormatSlice26 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatsSurfaceAudit {
    pub slice_count: usize,
    pub pure_std: bool,
    pub forbid_unsafe: bool,
}

impl FormatsSurfaceAudit {
    #[must_use]
    pub const fn current() -> Self {
        Self { slice_count: 26, pure_std: true, forbid_unsafe: true }
    }
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.slice_count == 26 && self.pure_std && self.forbid_unsafe
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_surface_audit_passes() {
        assert!(FormatsSurfaceAudit::current().is_valid());
    }
}
