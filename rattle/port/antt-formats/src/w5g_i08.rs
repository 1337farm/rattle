//! `WP-5g` format slice `w5g_i08`: Archive entry diffing by module name.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice08 { pub index: u32 }
impl FormatSlice08 { pub const fn new() -> Self { Self { index: 8 } } }
impl Default for FormatSlice08 { fn default() -> Self { Self::new() } }

use std::collections::BTreeMap;
use crate::w5g_i01::ArchiveEntry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}

#[must_use]
pub fn diff_archives(old: &[ArchiveEntry], new: &[ArchiveEntry]) -> ArchiveDiff {
    let om: BTreeMap<&str, &[u8]> = old.iter().map(|e| (e.name.as_str(), e.body.as_slice())).collect();
    let nm: BTreeMap<&str, &[u8]> = new.iter().map(|e| (e.name.as_str(), e.body.as_slice())).collect();
    let added = nm.keys().filter(|k| !om.contains_key(*k)).map(|k| (*k).to_string()).collect();
    let removed = om.keys().filter(|k| !nm.contains_key(*k)).map(|k| (*k).to_string()).collect();
    let changed = nm.iter().filter(|(k, v)| om.get(*k).is_some_and(|ov| ov != *v)).map(|(k, _)| (*k).to_string()).collect();
    ArchiveDiff { added, removed, changed }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_diff_tracks_added_removed_changed() {
        let a = [ArchiveEntry { name: "A".into(), body: vec![1] }, ArchiveEntry { name: "B".into(), body: vec![2] }];
        let b = [ArchiveEntry { name: "B".into(), body: vec![9] }, ArchiveEntry { name: "C".into(), body: vec![3] }];
        let d = diff_archives(&a, &b);
        assert_eq!(d.added, vec!["C"]);
        assert_eq!(d.removed, vec!["A"]);
        assert_eq!(d.changed, vec!["B"]);
    }
}
