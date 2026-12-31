//! De Bruijn Shadowing (`Locals`), Canonical Quoting, and Canonical Varint/Door Framing (`WP-5e`, Verifier Invariants 3, 4, 5).

use crate::w5e_i01::FrontError;
use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasher, Hasher};

/// Deterministic FNV-1a 64-bit hasher for `LocalsB`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Fnv1aBuildHasher;

/// Stateful FNV-1a 64-bit hasher.
#[derive(Debug, Clone, Copy)]
pub struct Fnv1aHasher(u64);

impl Default for Fnv1aHasher {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv1aHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

impl BuildHasher for Fnv1aBuildHasher {
    type Hasher = Fnv1aHasher;

    fn build_hasher(&self) -> Self::Hasher {
        Fnv1aHasher::default()
    }
}

/// Candidate A: `Locals` with `BTreeMap<String, Vec<u32>>` stack (Verifier Invariant 3).
#[derive(Debug, Default, Clone)]
pub struct LocalsA {
    pub names: Vec<Option<String>>,
    pub index: BTreeMap<String, Vec<u32>>,
}

impl LocalsA {
    /// Push a binder name; `"_"` shifts de Bruijn indices without binding in `index`.
    pub fn push(&mut self, name: &str) {
        let depth = self.names.len() as u32;
        if name == "_" {
            self.names.push(None);
        } else {
            self.names.push(Some(name.to_string()));
            self.index.entry(name.to_string()).or_default().push(depth);
        }
    }

    /// Push a record label; even `"_"` is bound when explicitly labeled.
    pub fn push_label(&mut self, name: &str) {
        let depth = self.names.len() as u32;
        self.names.push(Some(name.to_string()));
        self.index.entry(name.to_string()).or_default().push(depth);
    }

    /// Pop innermost binding, removing empty `Vec` entries from `index`.
    pub fn pop(&mut self) {
        if let Some(Some(name)) = self.names.pop() {
            if let Some(v) = self.index.get_mut(&name) {
                v.pop();
                if v.is_empty() {
                    self.index.remove(&name);
                }
            }
        }
    }

    /// Resolve `name@past` to de Bruijn index, or `Err(remaining_past)` when locals run out.
    pub fn index_of(&self, name: &str, past: usize) -> Result<u32, usize> {
        let total = self.names.len() as u32;
        match self.index.get(name) {
            Some(depths) if past < depths.len() => {
                let d = depths[depths.len() - 1 - past];
                Ok(total - 1 - d)
            }
            Some(depths) => Err(past - depths.len()),
            None => Err(past),
        }
    }
}

/// Candidate B: O(1) FNV-1a-hashed intrusive-list `LocalsB` with in-place head updates (`WP5E-ABBA-01` winner: -37.35%, 10/10).
#[derive(Debug, Default, Clone)]
pub struct LocalsB {
    pub names: Vec<Option<String>>,
    pub prev_same: Vec<u32>,
    pub head: HashMap<String, u32, Fnv1aBuildHasher>,
}

const NO_PREV: u32 = u32::MAX;

impl LocalsB {
    /// Push a binder name with in-place head update.
    pub fn push(&mut self, name: &str) {
        let depth = self.names.len() as u32;
        if name == "_" {
            self.names.push(None);
            self.prev_same.push(NO_PREV);
        } else {
            let prev = if let Some(slot) = self.head.get_mut(name) {
                let old = *slot;
                *slot = depth;
                old
            } else {
                self.head.insert(name.to_string(), depth);
                NO_PREV
            };
            self.names.push(Some(name.to_string()));
            self.prev_same.push(prev);
        }
    }

    /// Pop innermost binding cleanly restoring head pointer in-place or removing key.
    pub fn pop(&mut self) {
        if let (Some(name_opt), Some(prev)) = (self.names.pop(), self.prev_same.pop()) {
            if let Some(name) = name_opt {
                if prev == NO_PREV {
                    self.head.remove(name.as_str());
                } else if let Some(slot) = self.head.get_mut(name.as_str()) {
                    *slot = prev;
                }
            }
        }
    }

    /// Resolve `name@past` identically to `LocalsA::index_of`.
    pub fn index_of(&self, name: &str, past: usize) -> Result<u32, usize> {
        let total = self.names.len() as u32;
        let mut cur = match self.head.get(name) {
            Some(&d) => d,
            None => return Err(past),
        };
        let mut skipped = 0usize;
        while skipped < past {
            let next = self.prev_same[cur as usize];
            if next == NO_PREV {
                return Err(past - (skipped + 1));
            }
            cur = next;
            skipped += 1;
        }
        Ok(total - 1 - cur)
    }
}

/// True if character requires canonical `\u{...}` escaping (Verifier Invariant 4).
pub fn needs_escape(c: char) -> bool {
    matches!(c, '"' | '\\' | '\n' | '\r' | '\0' | '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}')
        || c.is_control()
}

/// Canonical quoted string writer (always encodes `"` as `\u{22}`, lowercase minimal hex).
pub fn quote_write(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        if needs_escape(c) {
            out.push_str(&format!("\\u{{{:x}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out.push('"');
    out
}

/// Canonical quoted string reader rejecting raw `"`, leading zeros, uppercase hex, and unnecessary escapes (Verifier Invariant 4).
pub fn quote_read(raw: &str) -> Result<String, FrontError> {
    if raw.len() < 2 || !raw.starts_with('"') || !raw.ends_with('"') {
        return Err(FrontError::InvalidEscape);
    }
    let inner = &raw[1..raw.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' || needs_escape(c) && c != '\\' {
            return Err(FrontError::InvalidEscape);
        }
        if c == '\\' {
            if chars.next() != Some('u') || chars.next() != Some('{') {
                return Err(FrontError::InvalidEscape);
            }
            let mut hex = String::new();
            let mut closed = false;
            for hc in chars.by_ref() {
                if hc == '}' {
                    closed = true;
                    break;
                }
                if !matches!(hc, '0'..='9' | 'a'..='f') {
                    return Err(FrontError::InvalidEscape);
                }
                hex.push(hc);
            }
            if !closed || hex.is_empty() || (hex.len() > 1 && hex.starts_with('0')) {
                return Err(FrontError::InvalidEscape);
            }
            let cp = u32::from_str_radix(&hex, 16).map_err(|_| FrontError::InvalidEscape)?;
            let decoded = char::from_u32(cp).ok_or(FrontError::InvalidEscape)?;
            if !needs_escape(decoded) {
                return Err(FrontError::InvalidEscape);
            }
            out.push(decoded);
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

/// Canonical varint decoder rejecting overlong encodings (`[0x80, 0x00]`) and 10th-byte overflow (`> 1`) (Verifier Invariant 5).
pub fn decode_varint_canonical(input: &[u8]) -> Result<(u64, usize), FrontError> {
    let mut acc = 0u64;
    for (i, &b) in input.iter().enumerate() {
        if i == 9 && b > 1 {
            return Err(FrontError::NonCanonicalVarint);
        }
        if i > 9 {
            return Err(FrontError::NonCanonicalVarint);
        }
        let low = (b & 0x7f) as u64;
        if (b & 0x80) == 0 {
            if i > 0 && b == 0 {
                return Err(FrontError::NonCanonicalVarint);
            }
            acc |= low << (i * 7);
            return Ok((acc, i + 1));
        }
        acc |= low << (i * 7);
    }
    Err(FrontError::TruncatedFrame)
}

/// Bounds-checked door list frame reader rejecting excessive count or trailing bytes (Verifier Invariant 5).
pub fn decode_door_list(frame: &[u8]) -> Result<Vec<u64>, FrontError> {
    let (count, mut pos) = decode_varint_canonical(frame)?;
    let rem = frame.len().saturating_sub(pos) as u64;
    if count > rem {
        return Err(FrontError::TruncatedFrame);
    }
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let (v, used) = decode_varint_canonical(&frame[pos..])?;
        out.push(v);
        pos += used;
    }
    if pos != frame.len() {
        return Err(FrontError::TrailingBytes);
    }
    Ok(out)
}

/// Bounds-checked `Shares::mark` back-reference resolver (Verifier Invariant 5).
pub fn resolve_back_ref(own: &[u32], here: usize, back: u32) -> Result<u32, FrontError> {
    let back_usize = back as usize;
    if back_usize == 0 || back_usize > here || here > own.len() {
        return Err(FrontError::InvalidBackRef);
    }
    Ok(own[here - back_usize])
}
