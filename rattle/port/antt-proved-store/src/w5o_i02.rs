//! W5o-I02: Core `Heap` + `Memo` store implementing `mk`/`mk_marked`, binder/loose-var rules,
//! `BVAR`/`FVAR`/`CLO`/`WCLO`/`BINDERS`, inline `Cells` with `spilt` fallback, and `BRIEF` near cache.

use std::collections::{BTreeSet, HashMap};

use crate::w5o_i01::{compute_weight, near_slot, node_hash, node_hash_t, HintIndex, IndexMode};
use crate::w5o_i05::Pool;
use crate::w5o_i06::{
    Arena, Cells, NodeRecord, StoreError, BUT_OPEN, OPEN_FLAG, PARAMS_FLAG, T,
};

pub const NONE: u8 = 0;
pub const BVAR: u8 = 1;
pub const FVAR: u8 = 2;
pub const PARAM: u8 = 3;
pub const NAT: u8 = 4;
pub const CLO: u8 = 5;
pub const WCLO: u8 = 6;
pub const BINDERS: u8 = 96;
pub const BRIEF: u8 = 2;
pub const NEAR_SLOTS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NearEntry {
    kind: u8,
    cx: T,
    a: T,
    val: T,
}

impl Default for NearEntry {
    fn default() -> Self {
        Self {
            kind: 0,
            cx: T::NONE,
            a: T::NONE,
            val: T::NONE,
        }
    }
}

#[derive(Debug)]
pub struct Memo {
    pub cells: Cells,
    table: HashMap<(u8, T, T, T, T), T>,
    spilt: HashMap<(u8, T, T), T>,
    near: Box<[NearEntry]>,
    live: bool,
}

impl Default for Memo {
    fn default() -> Self {
        Self::new()
    }
}

impl Memo {
    pub fn new() -> Self {
        Self {
            cells: Cells::default(),
            table: HashMap::new(),
            spilt: HashMap::new(),
            near: vec![NearEntry::default(); NEAR_SLOTS].into_boxed_slice(),
            live: true,
        }
    }

    pub fn forget(&mut self) {
        self.cells.forget();
        self.table.clear();
        self.spilt.clear();
        self.live = false;
    }

    pub fn get(&self, kind: u8, cx: T, a: T, b: T, c: T) -> T {
        if kind == BRIEF && b == T::NONE && c == T::NONE {
            if !self.live {
                return T::NONE;
            }
            let slot = near_slot(kind, cx.word(), a.word());
            let e = self.near[slot];
            if e.kind == kind && e.cx == cx && e.a == a {
                return e.val;
            }
            return T::NONE;
        }
        self.table.get(&(kind, cx, a, b, c)).copied().unwrap_or(T::NONE)
    }

    pub fn put(&mut self, kind: u8, cx: T, a: T, b: T, c: T, v: T) {
        if kind == BRIEF && b == T::NONE && c == T::NONE {
            if !self.live {
                self.near.fill(NearEntry::default());
                self.live = true;
            }
            let slot = near_slot(kind, cx.word(), a.word());
            self.near[slot] = NearEntry { kind, cx, a, val: v };
            return;
        }
        self.table.insert((kind, cx, a, b, c), v);
    }

    pub fn cell(&self, heap: &Heap, kind: u8, cx: T, a: T) -> T {
        let k = (kind as usize) & 1;
        if a.is_node() {
            if let Ok(rec) = heap.arena.get_record(a) {
                if rec.cell_epoch == self.cells.epoch && rec.cell_key == cx {
                    return rec.cells[k];
                }
            }
        }
        self.spilt.get(&(kind, cx, a)).copied().unwrap_or(T::NONE)
    }

    pub fn set_cell(&mut self, heap: &mut Heap, kind: u8, cx: T, a: T, v: T) {
        let k = (kind as usize) & 1;
        if a.is_node() {
            if let Ok(rec) = heap.arena.get_record_mut(a) {
                let both_empty = rec.cells[0] == T::NONE && rec.cells[1] == T::NONE;
                if rec.cell_epoch != self.cells.epoch {
                    rec.cell_epoch = self.cells.epoch;
                    rec.cell_key = cx;
                    rec.cells = [T::NONE, T::NONE];
                    rec.cells[k] = v;
                    return;
                } else if rec.cell_key == cx || both_empty {
                    rec.cell_key = cx;
                    rec.cells[k] = v;
                    return;
                }
            }
        }
        self.spilt.insert((kind, cx, a), v);
    }
}

#[derive(Debug)]
pub struct Heap {
    pub arena: Arena,
    pub nodes: Vec<T>,
    pub index: HintIndex,
    pub pool: Option<Pool>,
    spare: Vec<Vec<T>>,
}

impl Heap {
    pub fn new(lasting: bool, limit_bytes: usize) -> (Self, Memo) {
        Self::with_mode(lasting, false, limit_bytes, IndexMode::FlatOpenAddressed)
    }

    pub fn with_mode(
        lasting: bool,
        is_draft: bool,
        limit_bytes: usize,
        mode: IndexMode,
    ) -> (Self, Memo) {
        let heap = Self {
            arena: Arena::new(lasting, is_draft, limit_bytes),
            nodes: Vec::new(),
            index: HintIndex::new(mode),
            pool: None,
            spare: Vec::new(),
        };
        (heap, Memo::new())
    }

    pub fn join(&mut self, pool: &Pool, draft: bool) {
        self.pool = Some(pool.clone());
        self.arena.is_draft = draft;
    }

    pub fn owns(&self, t: T) -> bool {
        if !t.is_node() {
            return true;
        }
        t.generation() == self.arena.generation
            && t.is_task() == self.arena.is_task
            && t.node_index() < self.arena.records.len()
    }

    pub fn used(&self) -> usize {
        self.arena.used_bytes
    }

    pub fn reset(&mut self, memo: &mut Memo, limit_bytes: usize) -> Result<(), StoreError> {
        self.arena.reset(limit_bytes)?;
        self.nodes.clear();
        self.index.clear();
        memo.forget();
        Ok(())
    }

    pub fn take(&mut self) -> Vec<T> {
        self.spare.pop().unwrap_or_default()
    }

    pub fn give(&mut self, mut v: Vec<T>) {
        v.clear();
        if self.spare.len() < 16 {
            self.spare.push(v);
        }
    }

    pub fn aux(&self, t: T) -> u64 {
        if !t.is_node() {
            t.leaf_aux()
        } else {
            self.arena.get_record(t).map(|r| r.aux).unwrap_or(0)
        }
    }

    pub fn len(&self, t: T) -> usize {
        if !t.is_node() {
            0
        } else {
            self.arena.get_record(t).map(|r| r.kids.len()).unwrap_or(0)
        }
    }

    pub fn kid(&self, t: T, i: usize) -> T {
        if !t.is_node() {
            T::NONE
        } else {
            self.arena
                .get_record(t)
                .ok()
                .and_then(|r| r.kids.get(i).copied())
                .unwrap_or(T::NONE)
        }
    }

    pub fn loose(&self, t: T) -> usize {
        if t.tag() == BVAR {
            (t.leaf_aux() as usize).saturating_add(1)
        } else if !t.is_node() {
            0
        } else {
            self.arena.get_record(t).map(|r| r.loose).unwrap_or(0)
        }
    }

    pub fn mask(&self, t: T) -> u64 {
        if t.tag() == BVAR {
            let x = t.leaf_aux();
            if x < 64 { 1u64 << x } else { 0 }
        } else if !t.is_node() {
            0
        } else {
            self.arena.get_record(t).map(|r| r.mask).unwrap_or(0)
        }
    }

    pub fn listed(&self, t: T) -> usize {
        if !t.is_node() {
            0
        } else {
            self.arena.get_record(t).map(|r| r.listed.len()).unwrap_or(0)
        }
    }

    pub fn listed_at(&self, t: T, k: usize) -> Option<usize> {
        self.arena
            .get_record(t)
            .ok()
            .and_then(|r| r.listed.get(k).copied())
    }

    pub fn top(&self, t: T) -> u64 {
        if !t.is_node() {
            0
        } else {
            self.arena.get_record(t).map(|r| r.top).unwrap_or(0)
        }
    }

    pub fn weight(&self, t: T) -> u8 {
        if !t.is_node() {
            1
        } else {
            self.arena.get_record(t).map(|r| r.weight).unwrap_or(1)
        }
    }

    pub fn mk(&mut self, tag: u8, aux: u64, kids: &[T]) -> Result<T, StoreError> {
        self.mk_marked(0, tag, aux, kids)
    }

    pub fn mk_marked(&mut self, marks: u8, tag: u8, aux: u64, kids: &[T]) -> Result<T, StoreError> {
        if tag == BVAR {
            if !kids.is_empty() {
                return Err(StoreError::InvalidBvarKids { len: kids.len() });
            }
            if aux >= 0xFFFF_FFFF {
                return Err(StoreError::InvalidBvarAux { aux });
            }
            return Ok(T::leaf(BVAR, OPEN_FLAG | (marks & 0x07), aux));
        }

        if !self.arena.is_task && !self.arena.is_draft {
            for &k in kids {
                if k.is_task() {
                    return Err(StoreError::CrossHeapViolation);
                }
                if k.is_node() {
                    if let Ok(r) = self.arena.get_record(k) {
                        if r.is_draft {
                            return Err(StoreError::CrossHeapViolation);
                        }
                    }
                }
            }
        }

        if kids.is_empty() && tag != FVAR && (aux >> 48) == 0 {
            let mut flags = marks & 0x07;
            if tag == PARAM {
                flags |= PARAMS_FLAG;
            }
            return Ok(T::leaf(tag, flags, aux));
        }

        let is_fast = self.index.is_flat();
        let h = if is_fast {
            node_hash_t(tag, aux, kids)
        } else {
            let mut kid_words = Vec::with_capacity(kids.len());
            for &k in kids {
                kid_words.push(k.word());
            }
            node_hash(tag, aux, &kid_words)
        };

        if let Some(n_one_based) = self.index.find_with(h, |n| {
            let existing = self.nodes[(n - 1) as usize];
            if let Ok(r) = self.arena.get_record(existing) {
                r.tag == tag && r.aux == aux && r.kids.as_slice() == kids
            } else {
                false
            }
        }) {
            return Ok(self.nodes[(n_one_based - 1) as usize]);
        }

        let mut flags = marks & 0x07;
        let mut top = if tag == FVAR { aux.saturating_add(1) } else { 0 };
        let binder_start = if tag >= BINDERS {
            match tag {
                96 | 98 => 1usize,
                99 => 2usize,
                _ => 0usize,
            }
        } else {
            usize::MAX
        };

        let (loose, mask, listed, weight) = if is_fast {
            // Candidate B: Zero-alloc bitmask fast path when all loose vars <= 64
            let mut total_w: u16 = 1;
            let mut fast_mask: u64 = 0;
            let mut has_far = false;

            for (i, &k) in kids.iter().enumerate() {
                let k_flags = k.flags();
                let k_top = self.top(k);
                if k_top > top {
                    top = k_top;
                }
                total_w = total_w.saturating_add(self.weight(k) as u16);

                if (tag == CLO || tag == WCLO) && i == 0 {
                    flags |= k_flags & (BUT_OPEN & PARAMS_FLAG);
                    continue;
                }
                if (k_flags & PARAMS_FLAG) != 0 {
                    flags |= PARAMS_FLAG;
                }
                if !k.closed() {
                    let bind_shift = if i >= binder_start { 1usize } else { 0usize };
                    let k_loose = self.loose(k);
                    if k_loose <= 64 {
                        fast_mask |= self.mask(k) >> bind_shift;
                    } else if k.tag() == BVAR && k.leaf_aux() == 64 && bind_shift == 1 {
                        fast_mask |= 1u64 << 63;
                    } else {
                        has_far = true;
                    }
                }
            }

            let weight = if tag == CLO || tag == WCLO {
                1
            } else {
                total_w.min(255) as u8
            };

            if !has_far {
                let loose = if fast_mask == 0 {
                    0
                } else {
                    64 - fast_mask.leading_zeros() as usize
                };
                (loose, fast_mask, Vec::new(), weight)
            } else {
                let mut free_vars: BTreeSet<usize> = BTreeSet::new();
                for (i, &k) in kids.iter().enumerate() {
                    if (tag == CLO || tag == WCLO) && i == 0 {
                        continue;
                    }
                    if !k.closed() {
                        let bind_shift = if i >= binder_start { 1usize } else { 0usize };
                        if k.tag() == BVAR {
                            let x = k.leaf_aux() as usize;
                            if x >= bind_shift {
                                free_vars.insert(x - bind_shift);
                            }
                        } else if let Ok(r) = self.arena.get_record(k) {
                            if !r.listed.is_empty() {
                                for &x in &r.listed {
                                    if x >= bind_shift {
                                        free_vars.insert(x - bind_shift);
                                    }
                                }
                            } else {
                                for bit in 0..64usize {
                                    if (r.mask & (1u64 << bit)) != 0 && bit >= bind_shift {
                                        free_vars.insert(bit - bind_shift);
                                    }
                                }
                            }
                        }
                    }
                }
                let mut m = 0u64;
                let mut l = 0usize;
                for &v in &free_vars {
                    if v < 64 {
                        m |= 1u64 << v;
                    }
                    if v + 1 > l {
                        l = v + 1;
                    }
                }
                let listed = if l > 64 && free_vars.len() <= 64 {
                    free_vars.into_iter().collect()
                } else {
                    Vec::new()
                };
                (l, m, listed, weight)
            }
        } else {
            let mut kid_weights = Vec::with_capacity(kids.len());
            let mut free_vars: BTreeSet<usize> = BTreeSet::new();
            for (i, &k) in kids.iter().enumerate() {
                let k_flags = k.flags();
                let k_top = self.top(k);
                if k_top > top {
                    top = k_top;
                }
                kid_weights.push(self.weight(k));

                if (tag == CLO || tag == WCLO) && i == 0 {
                    flags |= k_flags & (BUT_OPEN & PARAMS_FLAG);
                    continue;
                }
                if (k_flags & PARAMS_FLAG) != 0 {
                    flags |= PARAMS_FLAG;
                }
                let bind_shift = if i >= binder_start { 1usize } else { 0usize };
                if !k.closed() {
                    let mut collected: Vec<usize> = Vec::new();
                    if k.tag() == BVAR {
                        collected.push(k.leaf_aux() as usize);
                    } else if let Ok(r) = self.arena.get_record(k) {
                        if !r.listed.is_empty() {
                            collected.extend_from_slice(&r.listed);
                        } else {
                            for bit in 0..64usize {
                                if (r.mask & (1u64 << bit)) != 0 {
                                    collected.push(bit);
                                }
                            }
                        }
                    }
                    for x in collected {
                        if x >= bind_shift {
                            free_vars.insert(x - bind_shift);
                        }
                    }
                }
            }
            let mut m = 0u64;
            let mut l = 0usize;
            for &v in &free_vars {
                if v < 64 {
                    m |= 1u64 << v;
                }
                if v + 1 > l {
                    l = v + 1;
                }
            }
            let listed = if l > 64 && free_vars.len() <= 64 {
                free_vars.into_iter().collect()
            } else {
                Vec::new()
            };
            (l, m, listed, compute_weight(tag, &kid_weights))
        };

        if loose > 0 {
            flags |= OPEN_FLAG;
        } else {
            flags &= BUT_OPEN;
        }

        let rec = NodeRecord {
            tag,
            flags,
            aux,
            kids: kids.to_vec(),
            loose,
            mask,
            listed,
            top,
            weight,
            is_draft: self.arena.is_draft,
            cell_epoch: 0,
            cell_key: T::NONE,
            cells: [T::NONE, T::NONE],
        };

        let handle = self.arena.push_record(rec)?;
        self.nodes.push(handle);
        let n_one_based = self.nodes.len() as u32;
        self.index.insert(h, n_one_based);
        Ok(handle)
    }

    pub fn is_made(&self, tag: u8, aux: u64, kids: &[T]) -> bool {
        if tag == BVAR || (kids.is_empty() && tag != FVAR && (aux >> 48) == 0) {
            return true;
        }
        let h = node_hash_t(tag, aux, kids);
        self.index
            .find_with(h, |n| {
                let existing = self.nodes[(n - 1) as usize];
                if let Ok(r) = self.arena.get_record(existing) {
                    r.tag == tag && r.aux == aux && r.kids.as_slice() == kids
                } else {
                    false
                }
            })
            .is_some()
    }
}
