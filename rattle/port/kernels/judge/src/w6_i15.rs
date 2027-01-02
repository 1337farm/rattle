//! W6-I15: Deterministic `WordsHasher` (`0x9E37_79B9_7F4A_7C15` + `spread`) & hash-consed `TermArena`.

use std::collections::{HashMap, HashSet};

use crate::native_nat::NatOp;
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
    BigNatLit(Vec<u8>),
    NatBin(NatOp, Tm, Tm),
    NatTy,
    EmptyTy,
    RecTy(Vec<(String, Tm)>),
    RecVal(Vec<(String, Tm)>),
    Proj(Tm, String),
    Sub(Tm, bool, Tm),
    InS(Tm),
    OutS(Tm),
    Ann(Tm, Tm),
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

    /// Computes whether De Bruijn variable `target_idx` occurs free in `tm`
    /// (DAG-memoized, safe for >= 65 binders without exponential blowup).
    pub fn mentions_var(&self, tm: Tm, target_idx: u32) -> bool {
        let mut visited: HashSet<(Tm, u32)> = HashSet::new();
        let mut stack = vec![(tm, target_idx)];
        while let Some((cur, idx)) = stack.pop() {
            if !visited.insert((cur, idx)) {
                continue;
            }
            match self.get(cur) {
                TermNode::Var(ix) => {
                    if *ix == idx {
                        return true;
                    }
                }
                TermNode::Type(_)
                | TermNode::NatLit(_)
                | TermNode::BigNatLit(_)
                | TermNode::NatTy
                | TermNode::EmptyTy => {}
                TermNode::Pi(dom, cod) => {
                    stack.push((*dom, idx));
                    if let Some(next) = idx.checked_add(1) {
                        stack.push((*cod, next));
                    }
                }
                TermNode::Lam(body) => {
                    if let Some(next) = idx.checked_add(1) {
                        stack.push((*body, next));
                    }
                }
                TermNode::App(f, a) | TermNode::Ann(f, a) | TermNode::NatBin(_, f, a) => {
                    stack.push((*f, idx));
                    stack.push((*a, idx));
                }
                TermNode::Let(def, body) => {
                    stack.push((*def, idx));
                    if let Some(next) = idx.checked_add(1) {
                        stack.push((*body, next));
                    }
                }
                TermNode::RecTy(fields) | TermNode::RecVal(fields) => {
                    for (_, t) in fields {
                        stack.push((*t, idx));
                    }
                }
                TermNode::Proj(base, _) | TermNode::InS(base) | TermNode::OutS(base) => {
                    stack.push((*base, idx));
                }
                TermNode::Sub(ty, _, val) => {
                    stack.push((*ty, idx));
                    stack.push((*val, idx));
                }
            }
        }
        false
    }
}
