//! `WP-5h` IDE slice `w5h_i08`: UTF-8 safe incremental `TextEdit` application.

use crate::w5h_i01::Span;

/// Slice descriptor for `w5h_i08`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdeSlice08 {
    pub index: u32,
}

impl IdeSlice08 {
    pub const fn new() -> Self {
        Self { index: 8 }
    }
}

impl Default for IdeSlice08 {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    pub span: Span,
    pub replacement: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditError {
    OutOfBounds,
    NonCharBoundary,
    InvertedSpan,
}

/// Apply a single UTF-8 boundary-checked edit to `source`.
pub fn apply_edit(source: &str, edit: &TextEdit) -> Result<String, EditError> {
    if edit.span.end < edit.span.start {
        return Err(EditError::InvertedSpan);
    }
    if edit.span.end > source.len() {
        return Err(EditError::OutOfBounds);
    }
    if !source.is_char_boundary(edit.span.start) || !source.is_char_boundary(edit.span.end) {
        return Err(EditError::NonCharBoundary);
    }
    let mut out = String::with_capacity(
        source.len() - edit.span.len() + edit.replacement.len(),
    );
    out.push_str(&source[..edit.span.start]);
    out.push_str(&edit.replacement);
    out.push_str(&source[edit.span.end..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_edit_patches_and_rejects_bad_boundaries() {
        let src = "αβγ";
        assert_eq!(
            apply_edit(
                src,
                &TextEdit {
                    span: Span { start: 1, end: 2 },
                    replacement: "x".into(),
                }
            ),
            Err(EditError::NonCharBoundary)
        );
        let patched = apply_edit(
            src,
            &TextEdit {
                span: Span { start: 2, end: 4 },
                replacement: "B".into(),
            },
        )
        .unwrap();
        assert_eq!(patched, "αBγ");
    }
}
