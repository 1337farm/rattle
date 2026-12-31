#![forbid(unsafe_code)]

use crate::w5l_i01::{put_u64, take_bool, take_u32_vec, take_u64, Item, Keyed, Place, TmId, TreeMode};

/// Syntax node in flat struct-of-arrays `Tree`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TmNode {
    Var(u32),
    ItemRef(Item),
    App(TmId, TmId),
    Lam(TmId),
    Pi(TmId, TmId),
    Let(TmId, TmId, TmId),
}

/// Flat CST `Tree` enforcing Verifier Invariants 2, 3, and 4:
/// - `tm_places.len() == tm_marks.len() == tms.len()`
/// - monotonic UTF-8-boundary `name_ends`
/// - cycle-safe iterative heap-worklist `parts_first` and `walk` (zero OS stack overflow).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tree {
    pub tms: Vec<TmNode>,
    pub tm_places: Vec<Place>,
    pub tm_marks: Vec<u8>,
    pub text: String,
    pub name_ends: Vec<u32>,
    pub opened_ahead: Vec<bool>,
    pub field_stars: Vec<bool>,
}

impl Tree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_tm(&mut self, node: TmNode, place: Place, mark: u8) -> TmId {
        let id = TmId(self.tms.len() as u32);
        self.tms.push(node);
        self.tm_places.push(place);
        self.tm_marks.push(mark);
        id
    }

    pub fn push_name(&mut self, s: &str) -> u32 {
        let idx = self.name_ends.len() as u32;
        self.text.push_str(s);
        self.name_ends.push(self.text.len() as u32);
        idx
    }

    pub fn name(&self, idx: u32) -> Option<&str> {
        let i = idx as usize;
        let end = *self.name_ends.get(i)? as usize;
        let start = if i == 0 {
            0
        } else {
            *self.name_ends.get(i - 1)? as usize
        };
        if start <= end && end <= self.text.len() && self.text.is_char_boundary(start) && self.text.is_char_boundary(end) {
            Some(&self.text[start..end])
        } else {
            None
        }
    }

    /// Structural integrity validator (Verifier Invariant 2).
    pub fn validate(&self) -> bool {
        if self.tm_places.len() != self.tms.len() || self.tm_marks.len() != self.tms.len() {
            return false;
        }
        let n = self.tms.len() as u32;
        for tm in &self.tms {
            match *tm {
                TmNode::App(a, b) | TmNode::Pi(a, b) => {
                    if a.0 >= n || b.0 >= n {
                        return false;
                    }
                }
                TmNode::Lam(b) => {
                    if b.0 >= n {
                        return false;
                    }
                }
                TmNode::Let(a, b, c) => {
                    if a.0 >= n || b.0 >= n || c.0 >= n {
                        return false;
                    }
                }
                TmNode::Var(_) | TmNode::ItemRef(_) => {}
            }
        }
        let mut prev = 0usize;
        for &end_u32 in &self.name_ends {
            let end = end_u32 as usize;
            if end < prev || end > self.text.len() || !self.text.is_char_boundary(end) {
                return false;
            }
            prev = end;
        }
        true
    }

    #[inline]
    pub fn kids(&self, id: TmId, mut f: impl FnMut(TmId)) {
        if let Some(&node) = self.tms.get(id.0 as usize) {
            match node {
                TmNode::App(a, b) | TmNode::Pi(a, b) => {
                    f(a);
                    f(b);
                }
                TmNode::Lam(b) => f(b),
                TmNode::Let(a, b, c) => {
                    f(a);
                    f(b);
                    f(c);
                }
                TmNode::Var(_) | TmNode::ItemRef(_) => {}
            }
        }
    }

    /// Iterative cycle-safe post-order traversal across all terms (`0..self.tms.len()`).
    /// Candidate A allocates a fresh `work` Vec per root & uses `Vec<bool>`.
    /// Candidate B hoists a single reusable `work` Vec & uses a packed `Vec<u64>` bitset.
    pub fn parts_first(&self, mode: TreeMode, mut visit: impl FnMut(TmId)) {
        let n = self.tms.len();
        match mode {
            TreeMode::Baseline => {
                let mut seen = vec![false; n];
                for raw in 0..n {
                    let mut work: Vec<(TmId, bool)> = vec![(TmId(raw as u32), false)];
                    while let Some((id, ready)) = work.pop() {
                        let idx = id.0 as usize;
                        if idx >= n {
                            continue;
                        }
                        if ready {
                            visit(id);
                            continue;
                        }
                        if seen[idx] {
                            continue;
                        }
                        seen[idx] = true;
                        work.push((id, true));
                        let start = work.len();
                        self.kids(id, |c| work.push((c, false)));
                        work[start..].reverse();
                    }
                }
            }
            TreeMode::HoistedBitset => {
                let words = (n + 63) / 64;
                let mut seen = vec![0u64; words];
                let mut work: Vec<(TmId, bool)> = Vec::with_capacity(64);
                for raw in 0..n {
                    if (seen[raw >> 6] & (1u64 << (raw & 63))) != 0 {
                        continue;
                    }
                    work.push((TmId(raw as u32), false));
                    while let Some((id, ready)) = work.pop() {
                        let idx = id.0 as usize;
                        if idx >= n {
                            continue;
                        }
                        if ready {
                            visit(id);
                            continue;
                        }
                        let mask = 1u64 << (idx & 63);
                        if (seen[idx >> 6] & mask) != 0 {
                            continue;
                        }
                        seen[idx >> 6] |= mask;
                        work.push((id, true));
                        let start = work.len();
                        self.kids(id, |c| work.push((c, false)));
                        work[start..].reverse();
                    }
                }
            }
        }
    }

    /// Cycle-safe iterative pre-order traversal (Verifier Invariant 4: never diverges on cycles).
    pub fn walk(&self, root: TmId, mut visit: impl FnMut(TmId) -> bool) {
        let n = self.tms.len();
        let mut seen = vec![0u64; (n + 63) / 64];
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let idx = id.0 as usize;
            if idx >= n {
                continue;
            }
            let mask = 1u64 << (idx & 63);
            if (seen[idx >> 6] & mask) != 0 {
                continue;
            }
            seen[idx >> 6] |= mask;
            if !visit(id) {
                continue;
            }
            let start = stack.len();
            self.kids(id, |c| stack.push(c));
            stack[start..].reverse();
        }
    }

    /// Canonical cache key (`Tree::key`, Verifier Invariant 3).
    pub fn key(&self, w: &mut Keyed, mode: TreeMode) {
        put_u64(&mut w.bytes, self.tms.len() as u64, mode);
        for (i, tm) in self.tms.iter().enumerate() {
            match *tm {
                TmNode::Var(v) => {
                    w.bytes.push(0);
                    put_u64(&mut w.bytes, v as u64, mode);
                }
                TmNode::ItemRef(it) => {
                    w.bytes.push(1);
                    w.key_item(it);
                }
                TmNode::App(a, b) => {
                    w.bytes.push(2);
                    put_u64(&mut w.bytes, a.0 as u64, mode);
                    put_u64(&mut w.bytes, b.0 as u64, mode);
                }
                TmNode::Lam(b) => {
                    w.bytes.push(3);
                    put_u64(&mut w.bytes, b.0 as u64, mode);
                }
                TmNode::Pi(a, b) => {
                    w.bytes.push(4);
                    put_u64(&mut w.bytes, a.0 as u64, mode);
                    put_u64(&mut w.bytes, b.0 as u64, mode);
                }
                TmNode::Let(a, b, c) => {
                    w.bytes.push(5);
                    put_u64(&mut w.bytes, a.0 as u64, mode);
                    put_u64(&mut w.bytes, b.0 as u64, mode);
                    put_u64(&mut w.bytes, c.0 as u64, mode);
                }
            }
            w.key_place(self.tm_places[i]);
            w.bytes.push(self.tm_marks[i]);
        }
        put_u64(&mut w.bytes, self.opened_ahead.len() as u64, mode);
        for &a in &self.opened_ahead {
            w.bytes.push(u8::from(a));
        }
        put_u64(&mut w.bytes, self.field_stars.len() as u64, mode);
        for &s in &self.field_stars {
            w.bytes.push(u8::from(s));
        }
    }

    /// Binary serialization (`Tree::put`).
    pub fn put(&self, out: &mut Vec<u8>, mode: TreeMode) {
        put_u64(out, self.tms.len() as u64, mode);
        for (i, tm) in self.tms.iter().enumerate() {
            match *tm {
                TmNode::Var(v) => {
                    out.push(0);
                    put_u64(out, v as u64, mode);
                }
                TmNode::ItemRef(it) => {
                    out.push(1);
                    put_u64(out, it.0 as u64, mode);
                }
                TmNode::App(a, b) => {
                    out.push(2);
                    put_u64(out, a.0 as u64, mode);
                    put_u64(out, b.0 as u64, mode);
                }
                TmNode::Lam(b) => {
                    out.push(3);
                    put_u64(out, b.0 as u64, mode);
                }
                TmNode::Pi(a, b) => {
                    out.push(4);
                    put_u64(out, a.0 as u64, mode);
                    put_u64(out, b.0 as u64, mode);
                }
                TmNode::Let(a, b, c) => {
                    out.push(5);
                    put_u64(out, a.0 as u64, mode);
                    put_u64(out, b.0 as u64, mode);
                    put_u64(out, c.0 as u64, mode);
                }
            }
            put_u64(out, self.tm_places[i].start as u64, mode);
            put_u64(out, self.tm_places[i].end as u64, mode);
            out.push(self.tm_marks[i]);
        }
        put_u64(out, self.text.len() as u64, mode);
        out.extend_from_slice(self.text.as_bytes());
        put_u64(out, self.name_ends.len() as u64, mode);
        for &e in &self.name_ends {
            put_u64(out, e as u64, mode);
        }
        match mode {
            TreeMode::Baseline => {
                let ahead: Vec<u8> = self.opened_ahead.iter().map(|&b| u8::from(b)).collect();
                let stars: Vec<u8> = self.field_stars.iter().map(|&b| u8::from(b)).collect();
                put_u64(out, ahead.len() as u64, mode);
                out.extend_from_slice(&ahead);
                put_u64(out, stars.len() as u64, mode);
                out.extend_from_slice(&stars);
            }
            TreeMode::HoistedBitset => {
                put_u64(out, self.opened_ahead.len() as u64, mode);
                for &b in &self.opened_ahead {
                    out.push(u8::from(b));
                }
                put_u64(out, self.field_stars.len() as u64, mode);
                for &b in &self.field_stars {
                    out.push(u8::from(b));
                }
            }
        }
    }

    /// Validating binary decoder (`Tree::take`, Verifier Invariants 1 & 2).
    pub fn take(r: &mut &[u8]) -> Option<Self> {
        let len = usize::try_from(take_u64(r)?).ok()?;
        if len > r.len() {
            return None;
        }
        let mut tms = Vec::with_capacity(len);
        let mut tm_places = Vec::with_capacity(len);
        let mut tm_marks = Vec::with_capacity(len);
        for _ in 0..len {
            let (&tag, rest) = r.split_first()?;
            *r = rest;
            let node = match tag {
                0 => TmNode::Var(u32::try_from(take_u64(r)?).ok()?),
                1 => TmNode::ItemRef(Item(u32::try_from(take_u64(r)?).ok()?)),
                2 => TmNode::App(
                    TmId(u32::try_from(take_u64(r)?).ok()?),
                    TmId(u32::try_from(take_u64(r)?).ok()?),
                ),
                3 => TmNode::Lam(TmId(u32::try_from(take_u64(r)?).ok()?)),
                4 => TmNode::Pi(
                    TmId(u32::try_from(take_u64(r)?).ok()?),
                    TmId(u32::try_from(take_u64(r)?).ok()?),
                ),
                5 => TmNode::Let(
                    TmId(u32::try_from(take_u64(r)?).ok()?),
                    TmId(u32::try_from(take_u64(r)?).ok()?),
                    TmId(u32::try_from(take_u64(r)?).ok()?),
                ),
                _ => return None,
            };
            let start = u32::try_from(take_u64(r)?).ok()?;
            let end = u32::try_from(take_u64(r)?).ok()?;
            let (&mark, rest2) = r.split_first()?;
            *r = rest2;
            tms.push(node);
            tm_places.push(Place { start, end });
            tm_marks.push(mark);
        }
        let text_len = usize::try_from(take_u64(r)?).ok()?;
        if text_len > r.len() {
            return None;
        }
        let (text_bytes, rest) = r.split_at(text_len);
        *r = rest;
        let text = core::str::from_utf8(text_bytes).ok()?.to_string();
        let name_ends = take_u32_vec(r)?;

        let ahead_len = usize::try_from(take_u64(r)?).ok()?;
        if ahead_len > r.len() {
            return None;
        }
        let mut opened_ahead = Vec::with_capacity(ahead_len);
        for _ in 0..ahead_len {
            opened_ahead.push(take_bool(r)?);
        }
        let stars_len = usize::try_from(take_u64(r)?).ok()?;
        if stars_len > r.len() {
            return None;
        }
        let mut field_stars = Vec::with_capacity(stars_len);
        for _ in 0..stars_len {
            field_stars.push(take_bool(r)?);
        }

        let tree = Self {
            tms,
            tm_places,
            tm_marks,
            text,
            name_ends,
            opened_ahead,
            field_stars,
        };
        if tree.validate() {
            Some(tree)
        } else {
            None
        }
    }
}
