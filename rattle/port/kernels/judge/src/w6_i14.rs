//! W6-I14: Global item table, stable append-only IDs, and deduplicated dependency `Mentions`
//! (pure-`std` implementation corresponding to `antt/kernels/judge/src/globals.rs`).

use std::collections::HashSet;

use crate::w6_i15::Tm;
use crate::w6_i20::{JudgeStop, Limit};

pub const JUDGE_SLICE_ID: &str = "W6-I14";
pub const MAX_CONS: u32 = 1 << 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DataId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RecId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SymId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Defined(Tm),
    Axiom,
    Sealed,
    Late,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefItem {
    pub id: DefId,
    pub item_id: ItemId,
    pub ty: Tm,
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mentions {
    own: Vec<u32>,
    more: Vec<u32>,
    whole: bool,
}

impl Mentions {
    /// Builds a deduplicated `Mentions` set where `more` contains strictly items in `all`
    /// not already present in `own`.
    pub fn new(own: &[u32], all: &[u32], whole: bool) -> Self {
        let mut own_seen = HashSet::with_capacity(own.len());
        let mut own_dedup = Vec::with_capacity(own.len());
        for &x in own {
            if own_seen.insert(x) {
                own_dedup.push(x);
            }
        }
        let mut more_seen = HashSet::new();
        let mut more = Vec::new();
        for &x in all {
            if !own_seen.contains(&x) && more_seen.insert(x) {
                more.push(x);
            }
        }
        Self {
            own: own_dedup,
            more,
            whole,
        }
    }

    pub fn own(&self) -> &[u32] {
        &self.own
    }

    pub fn more(&self) -> &[u32] {
        &self.more
    }

    pub fn whole(&self) -> bool {
        self.whole
    }
}

#[derive(Debug, Default)]
pub struct Globals {
    defs: Vec<DefItem>,
    next_item: u32,
    next_con: u32,
}

impl Globals {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_def(&mut self, ty: Tm, body: Body) -> Result<DefId, JudgeStop> {
        let def_idx = self.defs.len();
        if def_idx >= u32::MAX as usize || self.next_item == u32::MAX {
            return Err(JudgeStop::Limit(Limit::Ids));
        }
        let def_id = DefId(def_idx as u32);
        let item_id = ItemId(self.next_item);
        self.next_item += 1;
        self.defs.push(DefItem {
            id: def_id,
            item_id,
            ty,
            body,
        });
        Ok(def_id)
    }

    pub fn get_def(&self, id: DefId) -> Option<&DefItem> {
        self.defs.get(id.0 as usize)
    }

    pub fn alloc_con(&mut self) -> Result<ConId, JudgeStop> {
        Self::check_con_id(self.next_con)?;
        let id = ConId(self.next_con);
        self.next_con += 1;
        Ok(id)
    }

    pub fn check_con_id(raw: u32) -> Result<ConId, JudgeStop> {
        if raw >= MAX_CONS {
            Err(JudgeStop::Limit(Limit::Ids))
        } else {
            Ok(ConId(raw))
        }
    }
}

pub fn verify_judge_slice_14() -> bool {
    let m = Mentions::new(&[1, 3], &[1, 2, 3, 4], false);
    m.own() == [1, 3] && m.more() == [2, 4] && Globals::check_con_id(MAX_CONS).is_err()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_judge_slice_14() {
        assert!(verify_judge_slice_14());
        let mut g = Globals::new();
        let d0 = g.push_def(Tm(0), Body::Axiom).expect("d0");
        assert_eq!(g.get_def(d0).map(|d| d.item_id), Some(ItemId(0)));
        assert_eq!(Globals::check_con_id(MAX_CONS), Err(JudgeStop::Limit(Limit::Ids)));
    }
}
