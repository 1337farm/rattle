//! Byte-indexed `String` semantics with O(1) `CHAR_AT` and `SLICE` (`WP-5c`, Verifier Invariants 4 & 5).

/// `LEN(s)`: UTF-8 byte length.
pub fn str_len(s: &str) -> usize {
    s.len()
}

/// `COUNT(s)`: Unicode scalar count.
pub fn str_count(s: &str) -> usize {
    s.chars().count()
}

/// O(1) UTF-8 boundary check (inspects only `bytes[idx]`, never scans the string).
#[inline]
pub fn is_utf8_boundary_o1(bytes: &[u8], idx: usize) -> bool {
    if idx == 0 || idx == bytes.len() {
        return true;
    }
    if idx > bytes.len() {
        return false;
    }
    (bytes[idx] & 0b1100_0000) != 0b1000_0000
}

/// `CHAR_AT(s, i)`: O(1) scalar lookup; returns `'\0'` on continuation byte or `i >= s.len()`.
pub fn str_char_at(s: &str, idx: usize) -> char {
    let bytes = s.as_bytes();
    if idx >= bytes.len() || !is_utf8_boundary_o1(bytes, idx) {
        return '\0';
    }
    s[idx..].chars().next().unwrap_or('\0')
}

/// `SLICE(s, a, b)`: O(1) endpoint snap (`a` snaps up, `b` snaps down, at most 3 bytes per endpoint).
/// Returns `""` when snapped `a >= b`.
pub fn str_slice(s: &str, a: usize, b: usize) -> &str {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut lo = a.min(len);
    let mut steps = 0usize;
    while lo < len && !is_utf8_boundary_o1(bytes, lo) && steps < 4 {
        lo += 1;
        steps += 1;
    }
    let mut hi = b.min(len);
    steps = 0;
    while hi > 0 && !is_utf8_boundary_o1(bytes, hi) && steps < 4 {
        hi -= 1;
        steps += 1;
    }
    if lo >= hi {
        ""
    } else {
        &s[lo..hi]
    }
}

/// `FIND(s, t)`: returns `0` for `t == ""`, byte index of first match if found, or `s.len() + 1` if not found.
pub fn str_find(s: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    s.find(needle).unwrap_or(s.len() + 1)
}
