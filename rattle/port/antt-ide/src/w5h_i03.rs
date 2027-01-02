//! `WP-5h` IDE slice `w5h_i03`: Diagnostics, severity ranking, and deterministic sorting.

use crate::w5h_i01::Span;

/// Slice descriptor for `w5h_i03`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice03 {
    pub index: u32,
}

impl IdeSlice03 {
    pub const fn new() -> Self {
        Self { index: 3 }
    }
}

impl Default for IdeSlice03 {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Error,
    Warning,
    Info,
    Hint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub severity: Severity,
    pub code: u32,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiagnosticBag {
    items: Vec<Diagnostic>,
}

impl DiagnosticBag {
    #[must_use]
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn push(&mut self, diag: Diagnostic) {
        self.items.push(diag);
    }

    /// Sort deterministically by `(span.start, span.end, severity, code, message)` and deduplicate.
    pub fn canonicalize(&mut self) {
        self.items.sort_by(|a, b| {
            (a.span, a.severity, a.code, &a.message).cmp(&(b.span, b.severity, b.code, &b.message))
        });
        self.items.dedup();
    }

    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.items.iter().any(|d| d.severity == Severity::Error)
    }

    #[must_use]
    pub fn as_slice(&self) -> &[Diagnostic] {
        &self.items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_bag_sorts_and_dedups() {
        let mut bag = DiagnosticBag::new();
        let d1 = Diagnostic {
            span: Span { start: 10, end: 12 },
            severity: Severity::Warning,
            code: 2,
            message: "unused".into(),
        };
        let d0 = Diagnostic {
            span: Span { start: 2, end: 5 },
            severity: Severity::Error,
            code: 1,
            message: "mismatch".into(),
        };
        bag.push(d1.clone());
        bag.push(d0.clone());
        bag.push(d1);
        bag.canonicalize();
        assert!(bag.has_errors());
        assert_eq!(bag.as_slice().len(), 2);
        assert_eq!(bag.as_slice()[0], d0);
    }
}
