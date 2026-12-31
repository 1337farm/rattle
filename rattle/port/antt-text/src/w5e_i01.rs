//! UTF-8 & Line-Index Boundary Safety and Bounded Recursion (`WP-5e`, Verifier Invariants 1 & 2).

/// Structured front-end error (zero panic/unwind).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontError {
    ResourceLimit,
    WireDepthLimit,
    InvalidEscape,
    NonCanonicalVarint,
    TruncatedFrame,
    TrailingBytes,
    InvalidBackRef,
}

/// UTF-8 safe line index (`LineMap`) that never panics on out-of-range or mid-char offsets (Verifier Invariant 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineMap {
    pub line_starts: Vec<usize>,
    pub src_len: usize,
}

impl LineMap {
    /// Build line-start byte offset table for `src`.
    pub fn new(src: &str) -> Self {
        let mut line_starts = vec![0usize];
        for (i, b) in src.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(i + 1);
            }
        }
        Self { line_starts, src_len: src.len() }
    }

    /// Return 1-based `(line, col)` clamping `off` backward to a valid UTF-8 char boundary.
    pub fn line_col(&self, src: &str, off: usize) -> (usize, usize) {
        let mut clamped = off.min(src.len());
        while clamped > 0 && !src.is_char_boundary(clamped) {
            clamped -= 1;
        }
        let line_idx = self.line_starts.partition_point(|&s| s <= clamped).saturating_sub(1);
        let line_start = self.line_starts[line_idx];
        let col = src[line_start..clamped].chars().count() + 1;
        (line_idx + 1, col)
    }

    /// Map 1-based `(line, col)` to a valid UTF-8 byte offset without panicking.
    pub fn offset_of(&self, src: &str, line: usize, col: usize) -> usize {
        if self.line_starts.is_empty() {
            return 0;
        }
        let line_idx = line.saturating_sub(1).min(self.line_starts.len() - 1);
        let start = self.line_starts[line_idx];
        let end = self.line_starts.get(line_idx + 1).copied().unwrap_or(src.len());
        let slice = &src[start..end];
        let target_chars = col.saturating_sub(1);
        for (ci, (bi, _)) in slice.char_indices().enumerate() {
            if ci == target_chars {
                return start + bi;
            }
        }
        end
    }
}

/// Determine whether a `.` at byte offset `dot_pos` is a projection (adjacent to a non-whitespace Unicode scalar).
pub fn is_projection_dot(src: &str, dot_pos: usize) -> bool {
    if dot_pos == 0 || dot_pos > src.len() || !src.is_char_boundary(dot_pos) {
        return false;
    }
    match src[..dot_pos].chars().next_back() {
        Some(c) => !c.is_whitespace() && !matches!(c, '(' | '[' | '{' | ',' | ';'),
        None => false,
    }
}

/// Explicit stack/step budget for parser and scope lowering (Verifier Invariant 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackBudget {
    pub depth: u32,
    pub max_depth: u32,
    pub steps: u64,
    pub max_steps: u64,
}

impl StackBudget {
    /// Construct a new budget.
    pub const fn new(max_depth: u32, max_steps: u64) -> Self {
        Self { depth: 0, max_depth, steps: 0, max_steps }
    }

    /// Enter a recursive frame and consume one step.
    pub fn enter(&mut self) -> Result<(), FrontError> {
        if self.depth >= self.max_depth || self.steps >= self.max_steps {
            return Err(FrontError::ResourceLimit);
        }
        self.depth += 1;
        self.steps += 1;
        Ok(())
    }

    /// Leave a recursive frame.
    pub fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
}

/// Maximum wire nesting depth (`DEEPEST = 48`, Verifier Invariant 2).
pub const DEEPEST: u32 = 48;

/// Validate wire nesting depth (`depth < DEEPEST` succeeds, `depth >= DEEPEST` fails).
pub const fn check_wire_depth(depth: u32) -> Result<(), FrontError> {
    if depth >= DEEPEST {
        Err(FrontError::WireDepthLimit)
    } else {
        Ok(())
    }
}
