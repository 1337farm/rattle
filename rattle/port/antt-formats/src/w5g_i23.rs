//! `WP-5g` format slice `w5g_i23`: Deterministic key-value table serializer.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSlice23 { pub index: u32 }
impl FormatSlice23 { pub const fn new() -> Self { Self { index: 23 } } }
impl Default for FormatSlice23 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn encode_kv_lines(map: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    for (k, v) in map {
        out.push_str(k);
        out.push('=');
        out.push_str(v);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kv_lines_are_sorted_by_key() {
        let mut m = BTreeMap::new();
        m.insert("b".into(), "2".into());
        m.insert("a".into(), "1".into());
        assert_eq!(encode_kv_lines(&m), "a=1\nb=2\n");
    }
}
