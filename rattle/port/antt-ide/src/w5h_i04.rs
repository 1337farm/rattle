//! `WP-5h` IDE slice `w5h_i04`: Symbol index for definitions and references.

use std::collections::BTreeMap;

use crate::w5h_i01::{Span, TokenKind};

/// Slice descriptor for `w5h_i04`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice04 {
    pub index: u32,
}

impl IdeSlice04 {
    pub const fn new() -> Self {
        Self { index: 4 }
    }
}

impl Default for IdeSlice04 {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolEntry {
    pub id: u32,
    pub name: String,
    pub kind: TokenKind,
    pub def_span: Span,
    pub type_summary: String,
    pub references: Vec<Span>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SymbolIndex {
    by_id: BTreeMap<u32, SymbolEntry>,
}

impl SymbolIndex {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, entry: SymbolEntry) {
        self.by_id.insert(entry.id, entry);
    }

    pub fn add_reference(&mut self, id: u32, span: Span) -> bool {
        if let Some(entry) = self.by_id.get_mut(&id) {
            entry.references.push(span);
            true
        } else {
            false
        }
    }

    #[must_use]
    pub fn get(&self, id: u32) -> Option<&SymbolEntry> {
        self.by_id.get(&id)
    }

    #[must_use]
    pub fn iter(&self) -> impl Iterator<Item = &SymbolEntry> {
        self.by_id.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_index_tracks_defs_and_refs() {
        let mut idx = SymbolIndex::new();
        idx.insert(SymbolEntry {
            id: 7,
            name: "Nat".into(),
            kind: TokenKind::Type,
            def_span: Span { start: 0, end: 3 },
            type_summary: "Type 0".into(),
            references: Vec::new(),
        });
        assert!(idx.add_reference(7, Span { start: 10, end: 13 }));
        assert!(!idx.add_reference(99, Span { start: 0, end: 1 }));
        assert_eq!(idx.get(7).unwrap().references.len(), 1);
    }
}
