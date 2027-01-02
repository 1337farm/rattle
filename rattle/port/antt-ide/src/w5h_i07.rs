//! `WP-5h` IDE slice `w5h_i07`: LSP-style semantic token delta encoder.

use crate::w5h_i01::SpanItem;
use crate::w5h_i02::LineIndex;

/// Slice descriptor for `w5h_i07`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice07 {
    pub index: u32,
}

impl IdeSlice07 {
    pub const fn new() -> Self {
        Self { index: 7 }
    }
}

impl Default for IdeSlice07 {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SemanticDelta {
    pub delta_line: usize,
    pub delta_start: usize,
    pub length: usize,
    pub token_type: u8,
}

/// Encode sorted `SpanItem` entries into relative `(delta_line, delta_start, length, token_type)` tuples.
#[must_use]
pub fn encode_semantic_deltas(lines: &LineIndex, items: &[SpanItem]) -> Vec<SemanticDelta> {
    let mut sorted = items.to_vec();
    sorted.sort_by_key(|it| (it.span.start, it.span.end));
    let mut out = Vec::with_capacity(sorted.len());
    let mut prev_line = 0usize;
    let mut prev_col = 0usize;
    for it in sorted {
        let len = it.span.len();
        if len == 0 {
            continue;
        }
        let pos = lines.line_col(it.span.start);
        let delta_line = pos.line.saturating_sub(prev_line);
        let delta_start = if delta_line == 0 {
            pos.col.saturating_sub(prev_col)
        } else {
            pos.col
        };
        out.push(SemanticDelta {
            delta_line,
            delta_start,
            length: len,
            token_type: it.kind.index_b() as u8,
        });
        prev_line = pos.line;
        prev_col = pos.col;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::w5h_i01::{Span, TokenKind};

    #[test]
    fn semantic_deltas_encode_multiline_tokens() {
        let src = "def x\ndef y";
        let lines = LineIndex::new(src);
        let items = vec![
            SpanItem { span: Span { start: 0, end: 3 }, kind: TokenKind::Keyword, symbol_id: 1 },
            SpanItem { span: Span { start: 4, end: 5 }, kind: TokenKind::Variable, symbol_id: 2 },
            SpanItem { span: Span { start: 10, end: 11 }, kind: TokenKind::Variable, symbol_id: 3 },
        ];
        let enc = encode_semantic_deltas(&lines, &items);
        assert_eq!(enc.len(), 3);
        assert_eq!(enc[0].delta_line, 0);
        assert_eq!(enc[1].delta_line, 0);
        assert_eq!(enc[1].delta_start, 4);
        assert_eq!(enc[2].delta_line, 1);
        assert_eq!(enc[2].delta_start, 4);
    }
}
