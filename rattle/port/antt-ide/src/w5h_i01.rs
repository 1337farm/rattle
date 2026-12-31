//! UTF-8 safe `Span`, `TokenKind`, and binary-search interval index (`WP-5h`, Verifier Invariant 5).

/// Source byte span with saturating length and UTF-8 boundary snapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    /// Non-panicking saturating byte length (Verifier Invariant 5).
    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// True if the span covers zero bytes.
    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// Clamp and snap `(start, end)` onto valid UTF-8 char boundaries in `text` with `start <= end`.
    pub fn visible(text: &str, start: usize, end: usize) -> Self {
        let max = text.len();
        let mut s = start.min(max);
        let mut e = end.min(max);
        if e < s {
            e = s;
        }
        while s > 0 && !text.is_char_boundary(s) {
            s -= 1;
        }
        while e < max && !text.is_char_boundary(e) {
            e += 1;
        }
        if e < s {
            e = s;
        }
        Self { start: s, end: e }
    }
}

/// Compact `#[repr(u8)]` semantic token kind (Candidate B).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TokenKind {
    Keyword = 0,
    Type = 1,
    Function = 2,
    Variable = 3,
    Operator = 4,
    Comment = 5,
    Literal = 6,
    Punctuation = 7,
}

impl TokenKind {
    /// Candidate A: linear lookup over legend table.
    pub fn index_a(self) -> usize {
        const LEGEND: [TokenKind; 8] = [
            TokenKind::Keyword,
            TokenKind::Type,
            TokenKind::Function,
            TokenKind::Variable,
            TokenKind::Operator,
            TokenKind::Comment,
            TokenKind::Literal,
            TokenKind::Punctuation,
        ];
        LEGEND.iter().position(|&k| k == self).unwrap_or(0)
    }

    /// Candidate B: O(1) repr(u8) cast.
    pub const fn index_b(self) -> usize {
        self as usize
    }
}

/// Tagged span item for IDE hover/highlight queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanItem {
    pub span: Span,
    pub kind: TokenKind,
    pub symbol_id: u32,
}

/// Candidate A: linear scan over sorted spans for point query.
pub fn find_at_a(items: &[SpanItem], offset: usize) -> Option<SpanItem> {
    let mut best: Option<SpanItem> = None;
    for &it in items {
        if it.span.start <= offset && offset < it.span.end {
            match best {
                None => best = Some(it),
                Some(prev) if it.span.len() <= prev.span.len() => best = Some(it),
                _ => {}
            }
        }
    }
    best
}

/// Candidate B: prefix-max end interval index with `partition_point` binary search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanIndex {
    pub items: Vec<SpanItem>,
    pub prefix_max_end: Vec<usize>,
}

impl SpanIndex {
    /// Build sorted interval index.
    pub fn build(mut items: Vec<SpanItem>) -> Self {
        items.sort_by_key(|it| (it.span.start, it.span.end));
        let mut prefix_max_end = Vec::with_capacity(items.len());
        let mut mx = 0usize;
        for it in &items {
            if it.span.end > mx {
                mx = it.span.end;
            }
            prefix_max_end.push(mx);
        }
        Self { items, prefix_max_end }
    }

    /// Point query returning the tightest covering span (matches `find_at_a` exactly).
    pub fn find_at_b(&self, offset: usize) -> Option<SpanItem> {
        let upper = self.items.partition_point(|it| it.span.start <= offset);
        let mut best: Option<SpanItem> = None;
        let mut i = upper;
        while i > 0 {
            i -= 1;
            if self.prefix_max_end[i] <= offset {
                break;
            }
            let it = self.items[i];
            if it.span.start <= offset && offset < it.span.end {
                match best {
                    None => best = Some(it),
                    Some(prev) if it.span.len() < prev.span.len() => best = Some(it),
                    _ => {}
                }
            }
        }
        best
    }
}
