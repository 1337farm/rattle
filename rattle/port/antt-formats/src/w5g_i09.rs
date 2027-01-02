//! `WP-5g` format slice `w5g_i09`: Envelope header line parser (`--@ <key> <value>`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice09 { pub index: u32 }
impl FormatSlice09 { pub const fn new() -> Self { Self { index: 9 } } }
impl Default for FormatSlice09 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn parse_envelope_line(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("--@ ")?;
    let mut parts = rest.splitn(2, ' ');
    let key = parts.next()?;
    let val = parts.next()?;
    if key.is_empty() { None } else { Some((key, val)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn envelope_line_parser_extracts_key_val() {
        assert_eq!(parse_envelope_line("--@ shows 42"), Some(("shows", "42")));
        assert_eq!(parse_envelope_line("plain text"), None);
    }
}
