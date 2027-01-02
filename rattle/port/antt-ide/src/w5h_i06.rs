//! `WP-5h` IDE slice `w5h_i06`: Deterministic prefix completion over `SymbolIndex`.

use crate::w5h_i01::TokenKind;
use crate::w5h_i04::SymbolIndex;

/// Slice descriptor for `w5h_i06`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice06 {
    pub index: u32,
}

impl IdeSlice06 {
    pub const fn new() -> Self {
        Self { index: 6 }
    }
}

impl Default for IdeSlice06 {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionItem {
    pub label: String,
    pub kind: TokenKind,
    pub detail: String,
}

/// Return up to `limit` symbols whose name starts with `prefix`, sorted lexicographically.
#[must_use]
pub fn complete_prefix(symbols: &SymbolIndex, prefix: &str, limit: usize) -> Vec<CompletionItem> {
    let mut out: Vec<CompletionItem> = symbols
        .iter()
        .filter(|s| s.name.starts_with(prefix))
        .map(|s| CompletionItem {
            label: s.name.clone(),
            kind: s.kind,
            detail: s.type_summary.clone(),
        })
        .collect();
    out.sort_by(|a, b| a.label.cmp(&b.label));
    out.truncate(limit);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::w5h_i01::Span;
    use crate::w5h_i04::SymbolEntry;

    #[test]
    fn prefix_completion_sorts_and_limits() {
        let mut syms = SymbolIndex::new();
        for (id, name) in [(1, "nat_mul"), (2, "nat_add"), (3, "bool_not")] {
            syms.insert(SymbolEntry {
                id,
                name: name.into(),
                kind: TokenKind::Function,
                def_span: Span { start: 0, end: 1 },
                type_summary: "fn".into(),
                references: vec![],
            });
        }
        let res = complete_prefix(&syms, "nat_", 1);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].label, "nat_add");
    }
}
