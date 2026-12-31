#![forbid(unsafe_code)]

use std::collections::BTreeMap;

/// Execution mode for `WP5L-ABBA-01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeMode {
    /// Candidate A: per-node work Vec + Vec<bool> seen + byte-by-byte LEB128 + BTreeMap Keyed.
    Baseline,
    /// Candidate B: hoisted work stack + packed Vec<u64> bitset + stack-buffered LEB128 + flat Keyed.
    HoistedBitset,
}

/// Source span (`Place`) with start/end byte offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Place {
    pub start: u32,
    pub end: u32,
}

/// External item reference handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Item(pub u32);

/// Compact `TmId` handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TmId(pub u32);

/// Compact `Name` handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(pub u32);

/// Canonical LEB128 encoder (Candidate A: byte-by-byte; Candidate B: stack `[u8; 10]` + slice).
#[inline]
pub fn put_u64(out: &mut Vec<u8>, mut v: u64, mode: TreeMode) {
    match mode {
        TreeMode::Baseline => loop {
            let mut b = (v & 0x7f) as u8;
            v >>= 7;
            if v != 0 {
                b |= 0x80;
                out.push(b);
            } else {
                out.push(b);
                break;
            }
        },
        TreeMode::HoistedBitset => {
            let mut buf = [0u8; 10];
            let mut i = 0;
            loop {
                let b = (v & 0x7f) as u8;
                v >>= 7;
                if v != 0 {
                    buf[i] = b | 0x80;
                    i += 1;
                } else {
                    buf[i] = b;
                    i += 1;
                    break;
                }
            }
            out.extend_from_slice(&buf[..i]);
        }
    }
}

/// Canonical LEB128 decoder enforcing Verifier Invariant 1:
/// rejects overlong encodings, 10th byte > 1, and truncated streams.
pub fn take_u64(r: &mut &[u8]) -> Option<u64> {
    let mut out = 0u64;
    let mut shift = 0u32;
    loop {
        let (&b, rest) = r.split_first()?;
        *r = rest;
        if shift == 63 && b > 1 {
            return None;
        }
        if b == 0 && shift > 0 {
            return None;
        }
        out |= u64::from(b & 0x7f) << shift;
        if (b & 0x80) == 0 {
            return Some(out);
        }
        shift += 7;
        if shift > 63 {
            return None;
        }
    }
}

/// Canonical `bool` decoder rejecting any byte outside `{0, 1}` (Verifier Invariant 1).
pub fn take_bool(r: &mut &[u8]) -> Option<bool> {
    let (&b, rest) = r.split_first()?;
    *r = rest;
    match b {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

/// Bounded `Vec<u32>` decoder rejecting lengths exceeding remaining bytes (Verifier Invariant 1).
pub fn take_u32_vec(r: &mut &[u8]) -> Option<Vec<u32>> {
    let len = usize::try_from(take_u64(r)?).ok()?;
    if len > r.len() {
        return None;
    }
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let v = u32::try_from(take_u64(r)?).ok()?;
        out.push(v);
    }
    Some(out)
}

/// Canonical cache key builder (`Keyed`) enforcing Verifier Invariant 3:
/// alpha-renumbers external `Item` IDs sequentially (`0, 1, 2, ...`) and relativizes/omits `Place`.
#[derive(Debug, Clone)]
pub struct Keyed {
    pub bytes: Vec<u8>,
    pub cited: Vec<Item>,
    pub from: Option<u32>,
    numbers_btree: BTreeMap<Item, u32>,
    numbers_flat: Vec<(u32, u32)>,
    flat_mask: usize,
    mode: TreeMode,
}

impl Keyed {
    pub fn new(from: Option<u32>, mode: TreeMode) -> Self {
        let flat_cap = if mode == TreeMode::HoistedBitset { 1024 } else { 0 };
        Self {
            bytes: Vec::with_capacity(4096),
            cited: Vec::new(),
            from,
            numbers_btree: BTreeMap::new(),
            numbers_flat: vec![(u32::MAX, 0); flat_cap],
            flat_mask: flat_cap.saturating_sub(1),
            mode,
        }
    }

    pub fn key_item(&mut self, item: Item) {
        let num = match self.mode {
            TreeMode::Baseline => {
                if let Some(&n) = self.numbers_btree.get(&item) {
                    n
                } else {
                    let n = self.cited.len() as u32;
                    self.numbers_btree.insert(item, n);
                    self.cited.push(item);
                    n
                }
            }
            TreeMode::HoistedBitset => {
                let mut idx = (item.0.wrapping_mul(2654435761) as usize) & self.flat_mask;
                let mut found = None;
                for _ in 0..16 {
                    let (k, v) = self.numbers_flat[idx];
                    if k == item.0 {
                        found = Some(v);
                        break;
                    }
                    if k == u32::MAX {
                        let n = self.cited.len() as u32;
                        self.numbers_flat[idx] = (item.0, n);
                        self.cited.push(item);
                        found = Some(n);
                        break;
                    }
                    idx = (idx + 1) & self.flat_mask;
                }
                match found {
                    Some(n) => n,
                    None => {
                        if let Some(&n) = self.numbers_btree.get(&item) {
                            n
                        } else {
                            let n = self.cited.len() as u32;
                            self.numbers_btree.insert(item, n);
                            self.cited.push(item);
                            n
                        }
                    }
                }
            }
        };
        put_u64(&mut self.bytes, num as u64, self.mode);
    }

    pub fn key_place(&mut self, place: Place) {
        if let Some(base) = self.from {
            put_u64(&mut self.bytes, place.start.wrapping_sub(base) as u64, self.mode);
            put_u64(&mut self.bytes, place.end.wrapping_sub(base) as u64, self.mode);
        }
    }
}
