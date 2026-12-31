//! W6-I15: Deterministic `WordsHasher` (`0x9E37_79B9_7F4A_7C15` + `spread`) & hash-consed `TermArena`.

use std::collections::HashMap;

use crate::w6_i18::LevelId;
use crate::w6_i20::{JudgeStop, Limit};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tm(pub u32);

#[derive(Debug, Clone, Copy)]
pub struct WordsHasher {
    state: u64,
}

impl WordsHasher {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    #[inline]
    pub fn mix(&mut self, word: u64) {
        self.state = self
            .state
            .wrapping_add(word)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(26);
    }

    #[inline]
    pub const fn spread(h: u64) -> u64 {
        let x = h ^ (h >> 33);
        let x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        let x = x ^ (x >> 33);
        let x = x.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
        x ^ (x >> 33)
    }

    #[inline]
    pub const fn finish(self) -> u64 {
        Self::spread(self.state)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TermNode {
    Var(u32),
    Type(LevelId),
    Pi(Tm, Tm),
    Lam(Tm),
    App(Tm, Tm),
    Let(Tm, Tm),
    NatLit(u64),
    NatTy,
    EmptyTy,
    RecTy(Vec<(String, Tm)>),
    RecVal(Vec<(String, Tm)>),
    Proj(Tm, String),
    Sub(Tm, bool, Tm),
    InS(Tm),
    OutS(Tm),
}

#[derive(Debug)]
pub struct TermArena {
    nodes: Vec<TermNode>,
    intern: HashMap<TermNode, Tm>,
    seed: u64,
}

impl TermArena {
    pub fn new(seed: u64) -> Self {
        Self {
            nodes: Vec::new(),
            intern: HashMap::new(),
            seed,
        }
    }

    pub fn intern(&mut self, node: TermNode) -> Result<Tm, JudgeStop> {
        if let Some(&id) = self.intern.get(&node) {
            return Ok(id);
        }
        if self.nodes.len() >= u32::MAX as usize {
            return Err(JudgeStop::Limit(Limit::Ids));
        }
        let id = Tm(self.nodes.len() as u32);
        self.nodes.push(node.clone());
        self.intern.insert(node, id);
        Ok(id)
    }

    #[inline]
    pub fn get(&self, id: Tm) -> &TermNode {
        &self.nodes[id.0 as usize]
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    #[inline]
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Computes whether De Bruijn variable `target_idx` occurs free in `tm` (safe for >= 65 binders!).
    pub fn mentions_var(&self, tm: Tm, target_idx: u32) -> bool {
        match self.get(tm) {
            TermNode::Var(ix) => *ix == target_idx,
            TermNode::Type(_) | TermNode::NatLit(_) | TermNode::NatTy | TermNode::EmptyTy => false,
            TermNode::Pi(dom, cod) => {
                self.mentions_var(*dom, target_idx)
                    || self.mentions_var(*cod, target_idx.saturating_add(1))
            }
            TermNode::Lam(body) => self.mentions_var(*body, target_idx.saturating_add(1)),
            TermNode::App(f, a) => {
                self.mentions_var(*f, target_idx) || self.mentions_var(*a, target_idx)
            }
            TermNode::Let(def, body) => {
                self.mentions_var(*def, target_idx)
                    || self.mentions_var(*body, target_idx.saturating_add(1))
            }
            TermNode::RecTy(fields) | TermNode::RecVal(fields) => {
                fields.iter().any(|(_, t)| self.mentions_var(*t, target_idx))
            }
            TermNode::Proj(base, _) | TermNode::InS(base) | TermNode::OutS(base) => {
                self.mentions_var(*base, target_idx)
            }
            TermNode::Sub(ty, _, val) => {
                self.mentions_var(*ty, target_idx) || self.mentions_var(*val, target_idx)
            }
        }
    }
}
