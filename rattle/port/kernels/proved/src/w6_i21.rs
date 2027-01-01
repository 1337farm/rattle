//! Draft/Lasting arena isolation, memo invalidation, trusted-part containment, and `Census` completeness (`WP-6 T2`, Verifier Invariants 1 & 2).

use std::collections::{BTreeMap, BTreeSet};

/// Distinct handle for draft-arena nodes — cannot be inserted into lasting `Table` directly (Verifier Invariant 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DraftId(pub u32);

/// Distinct handle for lasting-arena nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LastingId(pub u32);

/// Node body kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    Embodied(u64),
    Axiom,
    ShelvedStub(u32),
    BindSort,
    BindOp,
}

/// Kernel error / refusal codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelError {
    TrustedBindRejected,
    DraftHandleLeaked,
    NoFrameTrailingBytes,
    DoorPoisoned,
    PackedTampered,
    GiftSignatureMismatch,
    CycleOrHeightViolation,
    WorkLimitExceeded,
    UnresolvedWantedSymbol,
}

/// Memo table that must be cleared across stage/task boundaries (Verifier Invariant 1).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MemoTable {
    pub check: BTreeMap<u64, bool>,
    pub stage: u32,
}

impl MemoTable {
    /// Transition stage and invalidate all cached memo entries.
    pub fn set_stage(&mut self, next_stage: u32) {
        self.stage = next_stage;
        self.forget();
    }

    /// Clear all cached memo entries.
    pub fn forget(&mut self) {
        self.check.clear();
    }
}

/// Committed definition entry in the lasting session table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionItem {
    pub id: u32,
    pub arity: u32,
    pub ty_digest: u64,
    pub body: BodyKind,
    pub trusted: bool,
    pub height: u64,
    pub deps: Vec<u32>,
}

/// Census report covering trust accounting and bodiless definitions (Verifier Invariant 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Census {
    pub on_trust: usize,
    pub absent: usize,
    pub without_a_body: Vec<u32>,
}

/// Session table holding lasting definitions and live shelf entries.
#[derive(Debug, Default, Clone)]
pub struct SessionTable {
    pub items: BTreeMap<u32, SessionItem>,
    pub shelf: BTreeMap<u32, Vec<u8>>,
    pub trusted_count: usize,
}

impl SessionTable {
    /// Commit an item, enforcing trusted-part containment and strict DAG height ordering (Verifier Invariants 2 & 4).
    pub fn commit(&mut self, mut item: SessionItem) -> Result<(), KernelError> {
        if item.trusted && matches!(item.body, BodyKind::BindSort | BodyKind::BindOp) {
            return Err(KernelError::TrustedBindRejected);
        }
        let mut max_dep_h = 0u64;
        for &d in &item.deps {
            if d == item.id {
                return Err(KernelError::CycleOrHeightViolation);
            }
            let dep = self.items.get(&d).ok_or(KernelError::CycleOrHeightViolation)?;
            if dep.height >= item.height && item.height != 0 {
                return Err(KernelError::CycleOrHeightViolation);
            }
            if dep.height >= max_dep_h {
                max_dep_h = dep.height.checked_add(1).ok_or(KernelError::WorkLimitExceeded)?;
            }
        }
        if item.height == 0 {
            item.height = max_dep_h.max(1);
        }
        let was_trusted = self.items.get(&item.id).map_or(false, |prev| prev.trusted);
        if item.trusted && !was_trusted {
            self.trusted_count = self.trusted_count.checked_add(1).ok_or(KernelError::WorkLimitExceeded)?;
        } else if !item.trusted && was_trusted {
            self.trusted_count = self.trusted_count.saturating_sub(1);
        }
        self.items.insert(item.id, item);
        Ok(())
    }

    /// Give a body to a previously declared stub, checking exact arity & type equality and acyclicity (Verifier Invariant 4).
    pub fn give(&mut self, id: u32, arity: u32, ty_digest: u64, body_digest: u64, deps: Vec<u32>) -> Result<(), KernelError> {
        let old = self.items.get(&id).ok_or(KernelError::GiftSignatureMismatch)?.clone();
        if old.arity != arity || old.ty_digest != ty_digest {
            return Err(KernelError::GiftSignatureMismatch);
        }
        // Check transitive acyclicity (no path from any dep back to `id`)
        let mut stack = deps.clone();
        let mut seen = BTreeSet::new();
        while let Some(u) = stack.pop() {
            if u == id {
                return Err(KernelError::CycleOrHeightViolation);
            }
            if seen.insert(u) {
                let it = self.items.get(&u).ok_or(KernelError::CycleOrHeightViolation)?;
                stack.extend_from_slice(&it.deps);
            }
        }
        let mut max_dep_h = 0u64;
        for &d in &deps {
            let dh = self.items[&d].height;
            if dh >= max_dep_h {
                max_dep_h = dh + 1;
            }
        }
        if let Some(entry) = self.items.get_mut(&id) {
            entry.body = BodyKind::Embodied(body_digest);
            entry.deps = deps;
            entry.height = entry.height.max(max_dep_h.max(1));
        }
        Ok(())
    }

    /// Compute complete `Census` over transitive dependency cone (Verifier Invariant 2).
    pub fn census(&self, roots: &[u32]) -> Census {
        let mut seen = BTreeSet::new();
        let mut stack = roots.to_vec();
        let mut absent = 0usize;
        let mut without_a_body = BTreeSet::new();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            match self.items.get(&id) {
                None => absent += 1,
                Some(it) => {
                    match it.body {
                        BodyKind::Axiom => {
                            without_a_body.insert(id);
                        }
                        BodyKind::ShelvedStub(slot) => {
                            if slot == 0 || !self.shelf.contains_key(&slot) {
                                without_a_body.insert(id);
                            }
                        }
                        BodyKind::Embodied(_) | BodyKind::BindSort | BodyKind::BindOp => {}
                    }
                    stack.extend_from_slice(&it.deps);
                }
            }
        }
        Census {
            on_trust: self.trusted_count,
            absent,
            without_a_body: without_a_body.into_iter().collect(),
        }
    }
}
