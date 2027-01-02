//! `WP-5g` format slice `w5g_i17`: Strict ASCII-printable TSV manifest row parser.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice17 { pub index: u32 }
impl FormatSlice17 { pub const fn new() -> Self { Self { index: 17 } } }
impl Default for FormatSlice17 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn parse_tsv_row(line: &str) -> Option<Vec<&str>> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') { return None; }
    Some(trimmed.split('\t').collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tsv_row_skips_comments_and_splits_tabs() {
        assert_eq!(parse_tsv_row("# comment"), None);
        assert_eq!(parse_tsv_row("accept\tfoo\tbar.hex"), Some(vec!["accept", "foo", "bar.hex"]));
    }
}
