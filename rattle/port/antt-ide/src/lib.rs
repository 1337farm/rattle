#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

//! Pure-`std` port of `antt-ide` (`WP-5h`).

pub mod w5h_i01;
pub mod w5h_i02;
pub mod w5h_i03;
pub mod w5h_i04;
pub mod w5h_i05;
pub mod w5h_i06;
pub mod w5h_i07;
pub mod w5h_i08;
pub mod w5h_i09;

#[cfg(test)]
mod tests {
    use super::w5h_i01::{find_at_a, Span, SpanIndex, SpanItem, TokenKind};

    #[test]
    fn inv5_span_utf8_boundaries_and_non_panicking_len() {
        let text = "αβγδε-hello";
        let sp = Span::visible(text, 1, 5);
        assert!(text.is_char_boundary(sp.start));
        assert!(text.is_char_boundary(sp.end));
        assert!(sp.start <= sp.end);

        let inv = Span { start: 10, end: 3 };
        assert_eq!(inv.len(), 0);
        assert!(inv.is_empty());

        let cl = Span::visible(text, 999, 10);
        assert_eq!(cl.start, text.len());
        assert_eq!(cl.end, text.len());
    }

    #[test]
    fn abba_parity_token_kind_and_span_index() {
        for k in [
            TokenKind::Keyword,
            TokenKind::Type,
            TokenKind::Function,
            TokenKind::Variable,
            TokenKind::Operator,
            TokenKind::Comment,
            TokenKind::Literal,
            TokenKind::Punctuation,
        ] {
            assert_eq!(k.index_a(), k.index_b());
        }
        let items = vec![
            SpanItem { span: Span { start: 0, end: 100 }, kind: TokenKind::Keyword, symbol_id: 1 },
            SpanItem { span: Span { start: 10, end: 40 }, kind: TokenKind::Type, symbol_id: 2 },
            SpanItem { span: Span { start: 15, end: 25 }, kind: TokenKind::Variable, symbol_id: 3 },
            SpanItem { span: Span { start: 50, end: 90 }, kind: TokenKind::Function, symbol_id: 4 },
        ];
        let idx = SpanIndex::build(items.clone());
        for off in 0..105 {
            assert_eq!(find_at_a(&items, off), idx.find_at_b(off));
        }
    }
}
