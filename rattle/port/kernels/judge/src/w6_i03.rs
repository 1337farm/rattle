//! W6-I03: Bidirectional `TypeChecker` with guaranteed `under()` rollback on `Err`,
//! `Type l : Type (l + 1)`, duplicate `RecTy`/`RecVal` label rejection, `MAX_WRITTEN` enforcement,
//! and full typing for `Ann`, `RecVal`, `Proj`, `Sub`, `InS`, `OutS`, `BigNatLit`, `NatBin`.

use std::collections::HashSet;

use crate::w6_i08::ConversionEngine;
use crate::w6_i12::{EvalEngine, Val};
use crate::w6_i15::{TermArena, TermNode, Tm};
use crate::w6_i18::LevelArena;
use crate::w6_i20::{JudgeStop, Meter, No};

#[derive(Debug, Clone)]
pub struct Context {
    pub env: Vec<Val>,
    pub types: Vec<Val>,
    pub face_tag: u64,
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl Context {
    pub fn new() -> Self {
        Self {
            env: Vec::new(),
            types: Vec::new(),
            face_tag: 0,
        }
    }

    pub fn push(&mut self, ty: Val) {
        let level = self.env.len() as u32;
        self.env.push(Val::NeutralVar(level));
        self.types.push(ty);
    }

    pub fn pop(&mut self) {
        self.env.pop();
        self.types.pop();
    }

    /// Executes `premise` under a temporary cofibration face substitution and ALWAYS rolls back
    /// context mutations on BOTH `Ok` and `Err` so face-substituted entries can never leak!
    pub fn under_face<T, F>(
        &mut self,
        face_id: u64,
        slot: usize,
        face_val: Val,
        premise: F,
    ) -> Result<T, JudgeStop>
    where
        F: FnOnce(&mut Self) -> Result<T, JudgeStop>,
    {
        let saved_face = self.face_tag;
        let saved_val = self.env.get(slot).cloned();
        self.face_tag = face_id;
        if let Some(entry) = self.env.get_mut(slot) {
            *entry = face_val;
        }
        let res = premise(self);
        self.face_tag = saved_face;
        if let (Some(orig), Some(entry)) = (saved_val, self.env.get_mut(slot)) {
            *entry = orig;
        }
        res
    }
}

#[derive(Debug)]
pub struct TypeChecker {
    pub eval: EvalEngine,
    pub conv: ConversionEngine,
}

impl TypeChecker {
    pub fn new(plain_way: bool) -> Self {
        Self {
            eval: EvalEngine::new(plain_way),
            conv: ConversionEngine::new(plain_way),
        }
    }

    pub fn infer(
        &mut self,
        arena: &TermArena,
        levels: &mut LevelArena,
        cx: &mut Context,
        tm: Tm,
        meter: &mut Meter,
    ) -> Result<Val, JudgeStop> {
        meter.tick(1)?;
        meter.enter_depth()?;
        let res = self.infer_inner(arena, levels, cx, tm, meter);
        meter.exit_depth();
        res
    }

    fn infer_inner(
        &mut self,
        arena: &TermArena,
        levels: &mut LevelArena,
        cx: &mut Context,
        tm: Tm,
        meter: &mut Meter,
    ) -> Result<Val, JudgeStop> {
        match arena.get(tm) {
            TermNode::Var(ix) => {
                let idx = *ix as usize;
                if idx >= cx.types.len() {
                    return Err(JudgeStop::Refusal(No::UnboundVariable));
                }
                Ok(cx.types[cx.types.len() - 1 - idx].clone())
            }
            TermNode::Type(lvl) => {
                levels.check_max_written(*lvl)?;
                let next = levels.succ(*lvl)?;
                Ok(Val::Type(next))
            }
            TermNode::NatLit(_) | TermNode::BigNatLit(_) => Ok(Val::NatTy),
            TermNode::NatBin(_, a, b) => {
                self.check(arena, levels, cx, *a, &Val::NatTy, meter)?;
                self.check(arena, levels, cx, *b, &Val::NatTy, meter)?;
                Ok(Val::NatTy)
            }
            TermNode::NatTy | TermNode::EmptyTy => Ok(Val::Type(levels.nat(0)?)),
            TermNode::Pi(dom, cod) => {
                let dom_sort = self.infer(arena, levels, cx, *dom, meter)?;
                let l1 = match dom_sort {
                    Val::Type(l) => l,
                    _ => return Err(JudgeStop::Refusal(No::TypeMismatch)),
                };
                let dom_val = self.eval.eval(arena, &cx.env, *dom, meter)?;
                cx.push(dom_val);
                let cod_res = self.infer(arena, levels, cx, *cod, meter);
                cx.pop();
                let l2 = match cod_res? {
                    Val::Type(l) => l,
                    _ => return Err(JudgeStop::Refusal(No::TypeMismatch)),
                };
                Ok(Val::Type(levels.max(l1, l2)?))
            }
            TermNode::App(f, a) => {
                let f_ty = self.infer(arena, levels, cx, *f, meter)?;
                match f_ty {
                    Val::Pi(dom, mut penv, cod) => {
                        self.check(arena, levels, cx, *a, &dom, meter)?;
                        let av = self.eval.eval(arena, &cx.env, *a, meter)?;
                        penv.push(av);
                        self.eval.eval(arena, &penv, cod, meter)
                    }
                    _ => Err(JudgeStop::Refusal(No::TypeMismatch)),
                }
            }
            TermNode::Ann(inner, ty) => {
                let ty_sort = self.infer(arena, levels, cx, *ty, meter)?;
                match ty_sort {
                    Val::Type(_) => {}
                    _ => return Err(JudgeStop::Refusal(No::TypeMismatch)),
                }
                let ty_val = self.eval.eval(arena, &cx.env, *ty, meter)?;
                self.check(arena, levels, cx, *inner, &ty_val, meter)?;
                Ok(ty_val)
            }
            TermNode::RecTy(fields) => {
                let mut seen = HashSet::new();
                let mut max_l = levels.nat(0)?;
                for (name, fty) in fields {
                    if !seen.insert(name.as_str()) {
                        return Err(JudgeStop::Refusal(No::InvalidRecordType));
                    }
                    let sort = self.infer(arena, levels, cx, *fty, meter)?;
                    match sort {
                        Val::Type(l) => max_l = levels.max(max_l, l)?,
                        _ => return Err(JudgeStop::Refusal(No::TypeMismatch)),
                    }
                }
                Ok(Val::Type(max_l))
            }
            TermNode::RecVal(fields) => {
                let mut seen = HashSet::new();
                let mut field_tys = Vec::with_capacity(fields.len());
                for (name, fval) in fields {
                    if !seen.insert(name.as_str()) {
                        return Err(JudgeStop::Refusal(No::InvalidRecordType));
                    }
                    let ty = self.infer(arena, levels, cx, *fval, meter)?;
                    field_tys.push((name.clone(), ty));
                }
                Ok(Val::RecTy(field_tys))
            }
            TermNode::Proj(base, label) => {
                let base_ty = self.infer(arena, levels, cx, *base, meter)?;
                match base_ty {
                    Val::RecTy(fields) => fields
                        .into_iter()
                        .find(|(k, _)| k == label)
                        .map(|(_, t)| t)
                        .ok_or(JudgeStop::Refusal(No::InvalidRecordType)),
                    _ => Err(JudgeStop::Refusal(No::TypeMismatch)),
                }
            }
            TermNode::Sub(ty, _face_top, boundary) => {
                let ty_sort = self.infer(arena, levels, cx, *ty, meter)?;
                let l = match ty_sort {
                    Val::Type(l) => l,
                    _ => return Err(JudgeStop::Refusal(No::TypeMismatch)),
                };
                let ty_val = self.eval.eval(arena, &cx.env, *ty, meter)?;
                self.check(arena, levels, cx, *boundary, &ty_val, meter)?;
                Ok(Val::Type(l))
            }
            TermNode::OutS(inner) => {
                let inner_ty = self.infer(arena, levels, cx, *inner, meter)?;
                match inner_ty {
                    Val::Sub(ty, _, _) => Ok(*ty),
                    _ => Err(JudgeStop::Refusal(No::TypeMismatch)),
                }
            }
            TermNode::Let(def, body) => {
                let def_ty = self.infer(arena, levels, cx, *def, meter)?;
                let def_val = self.eval.eval(arena, &cx.env, *def, meter)?;
                cx.env.push(def_val);
                cx.types.push(def_ty);
                let res = self.infer(arena, levels, cx, *body, meter);
                cx.pop();
                res
            }
            TermNode::Lam(_) | TermNode::InS(_) => Err(JudgeStop::Refusal(No::TypeMismatch)),
        }
    }

    pub fn check(
        &mut self,
        arena: &TermArena,
        levels: &mut LevelArena,
        cx: &mut Context,
        tm: Tm,
        expected: &Val,
        meter: &mut Meter,
    ) -> Result<(), JudgeStop> {
        meter.tick(1)?;
        match (arena.get(tm), expected) {
            (TermNode::Lam(body), Val::Pi(dom, penv, cod)) => {
                let fresh = Val::NeutralVar(cx.env.len() as u32);
                let mut nenv = penv.clone();
                nenv.push(fresh);
                let cod_ty = self.eval.eval(arena, &nenv, *cod, meter)?;
                cx.push((**dom).clone());
                let res = self.check(arena, levels, cx, *body, &cod_ty, meter);
                cx.pop();
                res
            }
            (TermNode::RecVal(fields), Val::RecTy(exp_fields)) => {
                if fields.len() != exp_fields.len() {
                    return Err(JudgeStop::Refusal(No::InvalidRecordType));
                }
                let mut seen = HashSet::new();
                for ((k, vtm), (ek, ety)) in fields.iter().zip(exp_fields.iter()) {
                    if k != ek || !seen.insert(k.as_str()) {
                        return Err(JudgeStop::Refusal(No::InvalidRecordType));
                    }
                    self.check(arena, levels, cx, *vtm, ety, meter)?;
                }
                Ok(())
            }
            (TermNode::InS(inner), Val::Sub(ty, face_top, boundary)) => {
                self.check(arena, levels, cx, *inner, ty, meter)?;
                if *face_top {
                    let v_inner = self.eval.eval(arena, &cx.env, *inner, meter)?;
                    let eq = self.conv.equal(
                        arena,
                        &mut self.eval,
                        cx.face_tag,
                        cx.env.len() as u32,
                        Some(ty),
                        &v_inner,
                        boundary,
                        meter,
                    )?;
                    if !eq {
                        return Err(JudgeStop::Refusal(No::TypeMismatch));
                    }
                }
                Ok(())
            }
            _ => {
                let inferred = self.infer(arena, levels, cx, tm, meter)?;
                let ok = self.conv.equal(
                    arena,
                    &mut self.eval,
                    cx.face_tag,
                    cx.env.len() as u32,
                    None,
                    &inferred,
                    expected,
                    meter,
                )?;
                if ok {
                    Ok(())
                } else {
                    Err(JudgeStop::Refusal(No::TypeMismatch))
                }
            }
        }
    }
}
