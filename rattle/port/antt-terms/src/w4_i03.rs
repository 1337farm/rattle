#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::HashMap;

use crate::w4_i01::{raised, FixedState, Ix, LevelId, Name, Resource, TermsMode, MAX_IDS, SCRATCH};
use crate::w4_i02::Level;

/// Slice handle into side-table fields (`RecTy` / `Rec`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fields {
    pub start: u32,
    pub len: u32,
}

/// Flat `Copy` core term node (`size_of::<Tm>() <= 24`, verified by compile-time assert).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tm {
    Var(Ix),
    Type(LevelId),
    Pi(Name, crate::w4_i01::TmId, crate::w4_i01::TmId),
    Lam(Name, crate::w4_i01::TmId),
    App(crate::w4_i01::TmId, crate::w4_i01::TmId),
    Let(Name, crate::w4_i01::TmId, crate::w4_i01::TmId),
    RecTy(Fields),
    Rec(Fields),
    CofAnd(crate::w4_i01::TmId, crate::w4_i01::TmId),
    CofTop,
}

const _: () = assert!(core::mem::size_of::<Tm>() <= 24);

/// Published item visibility and `owing` withholding table (Verifier Invariant 4).
#[derive(Debug, Clone)]
pub struct PublishedRow {
    pub item: crate::w4_i01::TmId,
    pub then: Option<(u32, crate::w4_i01::TmId)>,
    pub mark: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sees {
    pub own: u32,
    pub also: u32,
    pub bound: u32,
    pub nodes: u32,
}

#[derive(Debug, Clone, Default)]
pub struct PublishedItems {
    pub rows: Vec<PublishedRow>,
    pub owing: Vec<u32>,
}

impl PublishedItems {
    /// Enforce Verifier Invariant 4:
    /// - `id >= IDS_END` returns `None`
    /// - `id` in `owing` returns `None`
    /// - non-settled (`mark != 0`) row hidden unless `mark == sees.own` or (`mark == sees.also && id < sees.bound`)
    /// - `row.then` only visible when `end <= sees.nodes`, else falls back to `row.item`.
    pub fn get(&self, id: u32, sees: Sees) -> Option<crate::w4_i01::TmId> {
        if id >= crate::w4_i01::IDS_END || self.owing.contains(&id) {
            return None;
        }
        let row = self.rows.get(id as usize)?;
        if row.mark != 0 && row.mark != sees.own && !(row.mark == sees.also && id < sees.bound) {
            return None;
        }
        if let Some((end, body)) = row.then {
            if end <= sees.nodes {
                return Some(body);
            }
        }
        Some(row.item)
    }
}

/// Core pure-std term arena enforcing DAG acyclicity (`c.0 < parent.0`), scratch isolation (`>= SCRATCH`),
/// and supporting Candidate A (`Baseline`) vs Candidate B (`FastIntern`) for `WP4-ABBA-01`.
#[derive(Debug)]
pub struct Terms {
    final_nodes: RefCell<Vec<Tm>>,
    fast_nodes: Vec<Tm>,
    pub field_items: Vec<crate::w4_i01::TmId>,
    pub levels: Vec<Level>,
    level_ids: HashMap<Level, LevelId, FixedState>,
    const_levels: [Option<LevelId>; 32],
    scratch_base: u32,
    scratch_nodes: Vec<Tm>,
    mode: TermsMode,
}

impl Terms {
    pub fn new(mode: TermsMode) -> Self {
        let (baseline_cap, fast_cap) = match mode {
            TermsMode::Baseline => (65_536, 0),
            TermsMode::FastIntern => (0, 65_536),
        };
        Self {
            final_nodes: RefCell::new(Vec::with_capacity(baseline_cap)),
            fast_nodes: Vec::with_capacity(fast_cap),
            field_items: Vec::with_capacity(4096),
            levels: Vec::with_capacity(256),
            level_ids: HashMap::with_hasher(FixedState),
            const_levels: [None; 32],
            scratch_base: SCRATCH,
            scratch_nodes: Vec::with_capacity(64),
            mode,
        }
    }

    pub fn len(&self) -> usize {
        match self.mode {
            TermsMode::Baseline => self.final_nodes.borrow().len(),
            TermsMode::FastIntern => self.fast_nodes.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Intern a saturated `Level` (Candidate B uses `[Option<LevelId>; 32]` fast path for constants `0..32`).
    pub fn intern_level(&mut self, level: Level) -> Result<LevelId, Resource> {
        if self.mode == TermsMode::FastIntern
            && level.params.as_slice().is_empty()
            && level.constant < 32
        {
            let idx = level.constant as usize;
            if let Some(id) = self.const_levels[idx] {
                return Ok(id);
            }
            if self.levels.len() >= MAX_IDS as usize {
                return Err(Resource::Ids);
            }
            let id = LevelId(self.levels.len() as u32);
            self.levels.push(level.clone());
            self.level_ids.insert(level, id);
            self.const_levels[idx] = Some(id);
            return Ok(id);
        }
        if let Some(&id) = self.level_ids.get(&level) {
            return Ok(id);
        }
        if self.levels.len() >= MAX_IDS as usize {
            return Err(Resource::Ids);
        }
        let id = LevelId(self.levels.len() as u32);
        self.levels.push(level.clone());
        self.level_ids.insert(level, id);
        Ok(id)
    }

    /// Add a final term node, enforcing strict DAG acyclicity `c.0 < parent.0` (Verifier Invariant 2).
    pub fn add(&mut self, tm: Tm) -> Result<crate::w4_i01::TmId, Resource> {
        let next = self.len() as u32;
        if next >= SCRATCH || next >= MAX_IDS {
            return Err(Resource::Ids);
        }
        self.validate_children(tm, next)?;
        match self.mode {
            TermsMode::Baseline => self.final_nodes.borrow_mut().push(tm),
            TermsMode::FastIntern => self.fast_nodes.push(tm),
        }
        Ok(crate::w4_i01::TmId(next))
    }

    /// Add a scratch term node (`>= SCRATCH`) isolated from final nodes (Verifier Invariant 2).
    pub fn add_scratch(&mut self, tm: Tm) -> Result<crate::w4_i01::TmId, Resource> {
        let next = self
            .scratch_base
            .checked_add(self.scratch_nodes.len() as u32)
            .ok_or(Resource::Ids)?;
        if next >= MAX_IDS {
            return Err(Resource::Ids);
        }
        self.scratch_nodes.push(tm);
        Ok(crate::w4_i01::TmId(next))
    }

    /// Reset scratch region advancing `scratch_base` so old scratch IDs are NEVER reused (Verifier Invariant 2).
    pub fn reset_scratch(&mut self) {
        self.scratch_base = self
            .scratch_base
            .saturating_add(self.scratch_nodes.len() as u32)
            .saturating_add(1);
        self.scratch_nodes.clear();
    }

    #[inline]
    pub fn get(&self, id: crate::w4_i01::TmId) -> Option<Tm> {
        if id.0 >= SCRATCH {
            if id.0 < self.scratch_base {
                return None;
            }
            let off = (id.0 - self.scratch_base) as usize;
            return self.scratch_nodes.get(off).copied();
        }
        match self.mode {
            TermsMode::Baseline => self.final_nodes.borrow().get(id.0 as usize).copied(),
            TermsMode::FastIntern => self.fast_nodes.get(id.0 as usize).copied(),
        }
    }

    #[inline]
    fn validate_children(&self, tm: Tm, parent_id: u32) -> Result<(), Resource> {
        match tm {
            Tm::Var(_) | Tm::Type(_) | Tm::CofTop => Ok(()),
            Tm::Lam(_, b) => {
                if b.0 < parent_id {
                    Ok(())
                } else {
                    Err(Resource::CycleOrDangling)
                }
            }
            Tm::App(a, b) | Tm::Pi(_, a, b) | Tm::Let(_, a, b) | Tm::CofAnd(a, b) => {
                if a.0 < parent_id && b.0 < parent_id {
                    Ok(())
                } else {
                    Err(Resource::CycleOrDangling)
                }
            }
            Tm::RecTy(f) | Tm::Rec(f) => {
                let end = (f.start as usize)
                    .checked_add(f.len as usize)
                    .ok_or(Resource::Ids)?;
                if end > self.field_items.len() {
                    return Err(Resource::CycleOrDangling);
                }
                for &child in &self.field_items[f.start as usize..end] {
                    if child.0 >= parent_id {
                        return Err(Resource::CycleOrDangling);
                    }
                }
                Ok(())
            }
        }
    }

    /// Tree-exact De Bruijn `shift(t, cutoff, by)` enforcing Verifier Invariant 1:
    /// - `shift(t, cutoff, 0) == t`
    /// - `RecTy` shifts field `k` at `cutoff + k`; `Rec` shifts every field at `cutoff`.
    pub fn shift(
        &mut self,
        id: crate::w4_i01::TmId,
        cutoff: u32,
        by: u32,
    ) -> Result<crate::w4_i01::TmId, Resource> {
        if by == 0 {
            return Ok(id);
        }
        let tm = self.get(id).ok_or(Resource::CycleOrDangling)?;
        let shifted = match tm {
            Tm::Var(Ix(i)) => {
                if i < cutoff {
                    Tm::Var(Ix(i))
                } else {
                    Tm::Var(Ix(raised(i, by)?))
                }
            }
            Tm::Type(l) => Tm::Type(l),
            Tm::CofTop => Tm::CofTop,
            Tm::Lam(n, b) => Tm::Lam(n, self.shift(b, raised(cutoff, 1)?, by)?),
            Tm::Pi(n, a, b) => {
                let a2 = self.shift(a, cutoff, by)?;
                let b2 = self.shift(b, raised(cutoff, 1)?, by)?;
                Tm::Pi(n, a2, b2)
            }
            Tm::Let(n, v, b) => {
                let v2 = self.shift(v, cutoff, by)?;
                let b2 = self.shift(b, raised(cutoff, 1)?, by)?;
                Tm::Let(n, v2, b2)
            }
            Tm::App(a, b) => {
                let a2 = self.shift(a, cutoff, by)?;
                let b2 = self.shift(b, cutoff, by)?;
                Tm::App(a2, b2)
            }
            Tm::CofAnd(a, b) => {
                let a2 = self.shift(a, cutoff, by)?;
                let b2 = self.shift(b, cutoff, by)?;
                Tm::CofAnd(a2, b2)
            }
            Tm::RecTy(f) => {
                let end = f.start.checked_add(f.len).ok_or(Resource::CycleOrDangling)? as usize;
                let start_idx = f.start as usize;
                if end > self.field_items.len() { return Err(Resource::CycleOrDangling); }
                let items: Vec<_> = self.field_items[start_idx..end].to_vec();
                let mut new_items = Vec::with_capacity(items.len());
                for (k, child) in items.into_iter().enumerate() {
                    let k_u32 = u32::try_from(k).map_err(|_| Resource::Ids)?;
                    new_items.push(self.shift(child, raised(cutoff, k_u32)?, by)?);
                }
                let start_usize = self.field_items.len();
                let start = u32::try_from(start_usize).map_err(|_| Resource::Ids)?;
                let len = u32::try_from(new_items.len()).map_err(|_| Resource::Ids)?;
                self.field_items.extend(new_items);
                let res = self.add(Tm::RecTy(Fields { start, len }));
                if res.is_err() {
                    self.field_items.truncate(start_usize);
                }
                return res;
            }
            Tm::Rec(f) => {
                let end = f.start.checked_add(f.len).ok_or(Resource::CycleOrDangling)? as usize;
                let start_idx = f.start as usize;
                if end > self.field_items.len() { return Err(Resource::CycleOrDangling); }
                let items: Vec<_> = self.field_items[start_idx..end].to_vec();
                let mut new_items = Vec::with_capacity(items.len());
                for child in items {
                    new_items.push(self.shift(child, cutoff, by)?);
                }
                let start_usize = self.field_items.len();
                let start = u32::try_from(start_usize).map_err(|_| Resource::Ids)?;
                let len = u32::try_from(new_items.len()).map_err(|_| Resource::Ids)?;
                self.field_items.extend(new_items);
                let res = self.add(Tm::Rec(Fields { start, len }));
                if res.is_err() {
                    self.field_items.truncate(start_usize);
                }
                return res;
            }
        };
        self.add(shifted)
    }

    /// Iterative heap-worklist `fold_cof_by_loop` (Verifier Invariant 5: constant call-stack depth).
    pub fn fold_cof_by_loop(&self, root: crate::w4_i01::TmId) -> usize {
        let mut stack = vec![root];
        let mut count = 0usize;
        while let Some(id) = stack.pop() {
            if let Some(tm) = self.get(id) {
                count += 1;
                if let Tm::CofAnd(a, b) = tm {
                    stack.push(b);
                    stack.push(a);
                }
            }
        }
        count
    }

    /// De Bruijn placement equality (`is_placed`) returning `(equal, looked_at_steps)`.
    pub fn is_placed(
        &self,
        a: crate::w4_i01::TmId,
        b: crate::w4_i01::TmId,
    ) -> (bool, u64) {
        let mut stack = vec![(a, b)];
        let mut looked_at = 0u64;
        while let Some((x, y)) = stack.pop() {
            looked_at += 1;
            if x == y {
                continue;
            }
            match (self.get(x), self.get(y)) {
                (Some(Tm::Var(i)), Some(Tm::Var(j))) if i == j => {}
                (Some(Tm::Type(l1)), Some(Tm::Type(l2))) if l1 == l2 => {}
                (Some(Tm::CofTop), Some(Tm::CofTop)) => {}
                (Some(Tm::Lam(_, b1)), Some(Tm::Lam(_, b2))) => stack.push((b1, b2)),
                (Some(Tm::App(f1, a1)), Some(Tm::App(f2, a2)))
                | (Some(Tm::Pi(_, f1, a1)), Some(Tm::Pi(_, f2, a2)))
                | (Some(Tm::Let(_, f1, a1)), Some(Tm::Let(_, f2, a2)))
                | (Some(Tm::CofAnd(f1, a1)), Some(Tm::CofAnd(f2, a2))) => {
                    stack.push((a1, a2));
                    stack.push((f1, f2));
                }
                (Some(Tm::RecTy(f1)), Some(Tm::RecTy(f2)))
                | (Some(Tm::Rec(f1)), Some(Tm::Rec(f2))) => {
                    if f1.len != f2.len {
                        return (false, looked_at);
                    }
                    let e1 = match f1.start.checked_add(f1.len) {
                        Some(v) if (v as usize) <= self.field_items.len() => v as usize,
                        _ => return (false, looked_at),
                    };
                    let e2 = match f2.start.checked_add(f2.len) {
                        Some(v) if (v as usize) <= self.field_items.len() => v as usize,
                        _ => return (false, looked_at),
                    };
                    let s1 = &self.field_items[f1.start as usize..e1];
                    let s2 = &self.field_items[f2.start as usize..e2];
                    for (&c1, &c2) in s1.iter().zip(s2.iter()).rev() {
                        stack.push((c1, c2));
                    }
                }
                _ => return (false, looked_at),
            }
        }
        (true, looked_at)
    }
}
