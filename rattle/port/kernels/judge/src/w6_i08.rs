//! W6-I08: Typed definitional conversion (`ConversionEngine`) with context-scoped `PairsCache`,
//! typed `UnitsEntry` (zero sentinel aliasing between `Cheaply` and `OneElement`), and η-rules.

use std::collections::HashMap;

use crate::w6_i12::{EvalEngine, Val};
use crate::w6_i15::TermArena;
use crate::w6_i20::{JudgeStop, Meter};

/// Typed entry preventing `cheaply()` work estimates from ever aliasing `has_one_element()`!
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitsEntry {
    CheaplyWork(u64),
    HasOneElement(bool),
}

#[derive(Debug)]
pub struct PairsCache {
    table: HashMap<(u64, u32, Val, Val), bool>,
    pub hits: u64,
    pub misses: u64,
}

impl Default for PairsCache {
    fn default() -> Self {
        Self::new()
    }
}

impl PairsCache {
    pub fn new() -> Self {
        Self {
            table: HashMap::new(),
            hits: 0,
            misses: 0,
        }
    }

    pub fn clear(&mut self) {
        self.table.clear();
    }

    pub fn get(&mut self, face_tag: u64, depth: u32, a: &Val, b: &Val) -> Option<bool> {
        if let Some(&res) = self.table.get(&(face_tag, depth, a.clone(), b.clone())) {
            self.hits += 1;
            Some(res)
        } else {
            self.misses += 1;
            None
        }
    }

    pub fn insert(&mut self, face_tag: u64, depth: u32, a: Val, b: Val, eq: bool) {
        if self.table.len() >= (1 << 20) {
            self.table.clear();
        }
        self.table.insert((face_tag, depth, a, b), eq);
    }
}

#[derive(Debug)]
pub struct ConversionEngine {
    pub plain_way: bool,
    pub pairs: PairsCache,
    pub units: HashMap<Val, UnitsEntry>,
}

impl ConversionEngine {
    pub fn new(plain_way: bool) -> Self {
        Self {
            plain_way,
            pairs: PairsCache::new(),
            units: HashMap::new(),
        }
    }

    pub fn record_cheaply(&mut self, ty: Val, work: u64) {
        self.units.insert(ty, UnitsEntry::CheaplyWork(work));
    }

    pub fn has_one_element(&mut self, ty: &Val) -> bool {
        if let Some(&UnitsEntry::HasOneElement(b)) = self.units.get(ty) {
            return b;
        }
        let ans = match ty {
            Val::EmptyTy => true,
            Val::Sub(_, true, _) => true,
            Val::RecTy(fields) => fields.iter().all(|(_, fty)| self.has_one_element(fty)),
            _ => false,
        };
        self.units.insert(ty.clone(), UnitsEntry::HasOneElement(ans));
        ans
    }

    pub fn equal(
        &mut self,
        arena: &TermArena,
        eval: &mut EvalEngine,
        face_tag: u64,
        depth: u32,
        ty: Option<&Val>,
        a: &Val,
        b: &Val,
        meter: &mut Meter,
    ) -> Result<bool, JudgeStop> {
        meter.tick(1)?;
        meter.enter_depth()?;
        let res = self.equal_inner(arena, eval, face_tag, depth, ty, a, b, meter);
        meter.exit_depth();
        res
    }

    fn equal_inner(
        &mut self,
        arena: &TermArena,
        eval: &mut EvalEngine,
        face_tag: u64,
        depth: u32,
        ty: Option<&Val>,
        a: &Val,
        b: &Val,
        meter: &mut Meter,
    ) -> Result<bool, JudgeStop> {
        if let Some(t) = ty {
            if self.has_one_element(t) {
                return Ok(true);
            }
        }
        if a == b {
            return Ok(true);
        }
        if !self.plain_way {
            if let Some(cached) = self.pairs.get(face_tag, depth, a, b) {
                return Ok(cached);
            }
        }
        let eq = match (a, b) {
            (Val::Type(l1), Val::Type(l2)) => l1 == l2,
            (Val::NatLit(x), Val::NatLit(y)) => x == y,
            (Val::BigNatLit(_), Val::BigNatLit(_))
            | (Val::NatLit(_), Val::BigNatLit(_))
            | (Val::BigNatLit(_), Val::NatLit(_)) => a.as_biguint() == b.as_biguint(),
            (Val::NeutralNatBin(op1, x1, y1), Val::NeutralNatBin(op2, x2, y2)) => {
                op1 == op2
                    && self.equal(arena, eval, face_tag, depth, None, x1, x2, meter)?
                    && self.equal(arena, eval, face_tag, depth, None, y1, y2, meter)?
            }
            (Val::NatTy, Val::NatTy) | (Val::EmptyTy, Val::EmptyTy) => true,
            (Val::NeutralVar(x), Val::NeutralVar(y)) => x == y,
            (Val::NeutralApp(f1, a1), Val::NeutralApp(f2, a2)) => {
                self.equal(arena, eval, face_tag, depth, None, f1, f2, meter)?
                    && self.equal(arena, eval, face_tag, depth, None, a1, a2, meter)?
            }
            (Val::NeutralProj(b1, l1), Val::NeutralProj(b2, l2)) => {
                l1 == l2 && self.equal(arena, eval, face_tag, depth, None, b1, b2, meter)?
            }
            (Val::NeutralOutS(x), Val::NeutralOutS(y)) => {
                self.equal(arena, eval, face_tag, depth, None, x, y, meter)?
            }
            (Val::Pi(d1, e1, c1), Val::Pi(d2, e2, c2)) => {
                if !self.equal(arena, eval, face_tag, depth, None, d1, d2, meter)? {
                    false
                } else {
                    let fresh = Val::NeutralVar(depth);
                    let mut env1 = e1.clone();
                    env1.push(fresh.clone());
                    let mut env2 = e2.clone();
                    env2.push(fresh);
                    let v1 = eval.eval(arena, &env1, *c1, meter)?;
                    let v2 = eval.eval(arena, &env2, *c2, meter)?;
                    self.equal(arena, eval, face_tag, depth + 1, None, &v1, &v2, meter)?
                }
            }
            // η-equivalence: Lam vs Lam always compares bodies; Lam vs non-Lam ONLY fires at a Pi type!
            (Val::Lam(_, _), Val::Lam(_, _)) => {
                let fresh = Val::NeutralVar(depth);
                let va = eval.apply(arena, a.clone(), fresh.clone(), meter)?;
                let vb = eval.apply(arena, b.clone(), fresh, meter)?;
                let cod_ty = if let Some(Val::Pi(_, penv, cod)) = ty {
                    let mut nenv = penv.clone();
                    nenv.push(Val::NeutralVar(depth));
                    Some(eval.eval(arena, &nenv, *cod, meter)?)
                } else {
                    None
                };
                self.equal(
                    arena,
                    eval,
                    face_tag,
                    depth + 1,
                    cod_ty.as_ref(),
                    &va,
                    &vb,
                    meter,
                )?
            }
            (Val::Lam(_, _), _) | (_, Val::Lam(_, _)) if matches!(ty, Some(Val::Pi(..))) => {
                let fresh = Val::NeutralVar(depth);
                let va = eval.apply(arena, a.clone(), fresh.clone(), meter)?;
                let vb = eval.apply(arena, b.clone(), fresh, meter)?;
                let cod_ty = if let Some(Val::Pi(_, penv, cod)) = ty {
                    let mut nenv = penv.clone();
                    nenv.push(Val::NeutralVar(depth));
                    Some(eval.eval(arena, &nenv, *cod, meter)?)
                } else {
                    None
                };
                self.equal(
                    arena,
                    eval,
                    face_tag,
                    depth + 1,
                    cod_ty.as_ref(),
                    &va,
                    &vb,
                    meter,
                )?
            }
            (Val::RecTy(f1), Val::RecTy(f2)) | (Val::RecVal(f1), Val::RecVal(f2)) => {
                if f1.len() != f2.len() {
                    false
                } else {
                    let mut all = true;
                    for ((k1, v1), (k2, v2)) in f1.iter().zip(f2.iter()) {
                        if k1 != k2 || !self.equal(arena, eval, face_tag, depth, None, v1, v2, meter)? {
                            all = false;
                            break;
                        }
                    }
                    all
                }
            }
            (Val::Sub(t1, top1, b1), Val::Sub(t2, top2, b2)) => {
                top1 == top2
                    && self.equal(arena, eval, face_tag, depth, None, t1, t2, meter)?
                    && self.equal(arena, eval, face_tag, depth, None, b1, b2, meter)?
            }
            (Val::InS(x), Val::InS(y)) => {
                self.equal(arena, eval, face_tag, depth, None, x, y, meter)?
            }
            _ => false,
        };
        if !self.plain_way {
            self.pairs.insert(face_tag, depth, a.clone(), b.clone(), eq);
        }
        Ok(eq)
    }
}
