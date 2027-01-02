//! `WP-5h` IDE slice `w5h_i09`: Versioned document snapshot & incremental IDE cache.

use std::collections::BTreeMap;

use crate::w5h_i02::LineIndex;
use crate::w5h_i03::DiagnosticBag;

/// Slice descriptor for `w5h_i09`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice09 {
    pub index: u32,
}

impl IdeSlice09 {
    pub const fn new() -> Self {
        Self { index: 9 }
    }
}

impl Default for IdeSlice09 {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSnapshot {
    pub uri: String,
    pub version: u64,
    pub text: String,
    pub lines: LineIndex,
    pub diagnostics: DiagnosticBag,
}

impl DocumentSnapshot {
    #[must_use]
    pub fn new(uri: impl Into<String>, version: u64, text: impl Into<String>) -> Self {
        let text = text.into();
        let lines = LineIndex::new(&text);
        Self {
            uri: uri.into(),
            version,
            text,
            lines,
            diagnostics: DiagnosticBag::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IdeCache {
    docs: BTreeMap<String, DocumentSnapshot>,
}

impl IdeCache {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Upsert a snapshot only if `version` is strictly newer (or new URI); returns `true` if updated.
    pub fn upsert(&mut self, snap: DocumentSnapshot) -> bool {
        if let Some(existing) = self.docs.get(&snap.uri) {
            if snap.version <= existing.version {
                return false;
            }
        }
        self.docs.insert(snap.uri.clone(), snap);
        true
    }

    #[must_use]
    pub fn get(&self, uri: &str) -> Option<&DocumentSnapshot> {
        self.docs.get(uri)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.docs.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ide_cache_enforces_monotonic_versions() {
        let mut cache = IdeCache::new();
        assert!(cache.upsert(DocumentSnapshot::new("a.rant", 1, "v1")));
        assert!(!cache.upsert(DocumentSnapshot::new("a.rant", 1, "stale")));
        assert!(cache.upsert(DocumentSnapshot::new("a.rant", 2, "v2\nline2")));
        assert_eq!(cache.get("a.rant").unwrap().lines.line_count(), 2);
    }
}
