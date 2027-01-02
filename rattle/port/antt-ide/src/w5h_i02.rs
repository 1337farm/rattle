//! `WP-5h` IDE slice `w5h_i02`: UTF-8 safe `LineIndex` (byte offset <-> 0-based line/column).

/// Slice descriptor for `w5h_i02`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice02 {
    pub index: u32,
}

impl IdeSlice02 {
    pub const fn new() -> Self {
        Self { index: 2 }
    }
}

impl Default for IdeSlice02 {
    fn default() -> Self {
        Self::new()
    }
}

/// 0-based line and UTF-8 byte column position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LineCol {
    pub line: usize,
    pub col: usize,
}

/// Precomputed line-start byte offsets for O(log N) offset <-> line/col mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIndex {
    line_starts: Vec<usize>,
    text_len: usize,
}

impl LineIndex {
    /// Build a `LineIndex` for `text`.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let mut line_starts = vec![0usize];
        for (idx, b) in text.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(idx + 1);
            }
        }
        Self {
            line_starts,
            text_len: text.len(),
        }
    }

    /// Number of lines in the indexed document.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// Map a byte offset (clamped to document length) to `(line, col)`.
    #[must_use]
    pub fn line_col(&self, offset: usize) -> LineCol {
        let clamped = offset.min(self.text_len);
        let line = match self.line_starts.binary_search(&clamped) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        LineCol {
            line,
            col: clamped.saturating_sub(self.line_starts[line]),
        }
    }

    /// Map `(line, col)` back to a clamped byte offset.
    #[must_use]
    pub fn offset(&self, pos: LineCol) -> usize {
        let Some(&start) = self.line_starts.get(pos.line) else {
            return self.text_len;
        };
        start.saturating_add(pos.col).min(self.text_len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_index_roundtrip_and_clamping() {
        let src = "alpha\nbeta\ngamma";
        let idx = LineIndex::new(src);
        assert_eq!(idx.line_count(), 3);
        assert_eq!(idx.line_col(0), LineCol { line: 0, col: 0 });
        assert_eq!(idx.line_col(6), LineCol { line: 1, col: 0 });
        assert_eq!(idx.line_col(13), LineCol { line: 2, col: 2 });
        assert_eq!(idx.offset(LineCol { line: 2, col: 2 }), 13);
        assert_eq!(idx.offset(LineCol { line: 99, col: 0 }), src.len());
    }
}
