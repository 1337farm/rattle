//! `WP-5h` IDE slice `w5h_i05`: Hover lookup combining `SpanIndex` and `SymbolIndex`.

use crate::w5h_i01::{Span, SpanIndex};
use crate::w5h_i04::SymbolIndex;

/// Slice descriptor for `w5h_i05`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice05 {
    pub index: u32,
}

impl IdeSlice05 {
    pub const fn new() -> Self {
        Self { index: 5 }
    }
}

impl Default for IdeSlice05 {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoverInfo {
    pub span: Span,
    pub symbol_name: String,
    pub type_summary: String,
}

/// Resolve hover info for `offset` using the innermost span in `spans` and `symbols`.
#[must_use]
pub fn hover_at(spans: &SpanIndex, symbols: &SymbolIndex, offset: usize) -> Option<HoverInfo> {
    let item = spans.find_at_b(offset)?;
    let sym = symbols.get(item.symbol_id)?;
    Some(HoverInfo {
        span: item.span,
        symbol_name: sym.name.clone(),
        type_summary: sym.type_summary.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::w5h_i01::{SpanItem, TokenKind};
    use crate::w5h_i04::SymbolEntry;

    #[test]
    fn hover_resolves_innermost_symbol() {
        let spans = SpanIndex::build(vec![SpanItem {
            span: Span { start: 4, end: 8 },
            kind: TokenKind::Function,
            symbol_id: 1,
        }]);
        let mut syms = SymbolIndex::new();
        syms.insert(SymbolEntry {
            id: 1,
            name: "succ".into(),
            kind: TokenKind::Function,
            def_span: Span { start: 4, end: 8 },
            type_summary: "Nat -> Nat".into(),
            references: vec![],
        });
        let h = hover_at(&spans, &syms, 5).expect("hover");
        assert_eq!(h.symbol_name, "succ");
        assert_eq!(h.type_summary, "Nat -> Nat");
        assert!(hover_at(&spans, &syms, 0).is_none());
    }
}
