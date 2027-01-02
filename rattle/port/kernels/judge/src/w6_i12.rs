//! W6-I12: Pure-std NbE / WHNF `EvalEngine` with toggleable `closed_values` memoization (`plain_way`),
//! native `BigUint` literals, and metered `NatBin` reduction.

use std::collections::HashMap;

use crate::bigint::{BigUint, MAX_BIGUINT_LIMBS};
use crate::native_nat::{biguint_to_u64, eval_nat_op, NatOp};
use crate::w6_i15::{TermArena, TermNode, Tm};
use crate::w6_i18::LevelId;
use crate::w6_i20::{JudgeStop, Limit, Meter, No};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Val {
    NeutralVar(u32),
    NeutralApp(Box<Val>, Box<Val>),
    NeutralProj(Box<Val>, String),
    NeutralOutS(Box<Val>),
    NeutralNatBin(NatOp, Box<Val>, Box<Val>),
    Type(LevelId),
    NatLit(u64),
    BigNatLit(Vec<u8>),
    NatTy,
    EmptyTy,
    Pi(Box<Val>, Vec<Val>, Tm),
    Lam(Vec<Val>, Tm),
    RecTy(Vec<(String, Val)>),
    RecVal(Vec<(String, Val)>),
    Sub(Box<Val>, bool, Box<Val>),
    InS(Box<Val>),
}

impl Val {
    /// Extract canonical `BigUint` from `NatLit` or `BigNatLit`.
    #[must_use]
    pub fn as_biguint(&self) -> Option<BigUint> {
        match self {
            Self::NatLit(n) => Some(BigUint::from_u64(*n)),
            Self::BigNatLit(bytes) => Some(BigUint::from_le_bytes(bytes)),
            _ => None,
        }
    }

    /// Construct canonical `NatLit(u64)` when `n` fits in `u64`, otherwise trimmed `BigNatLit`.
    #[must_use]
    pub fn from_biguint(n: &BigUint) -> Self {
        if let Some(small) = biguint_to_u64(n) {
            Self::NatLit(small)
        } else {
            let mut bytes = n.to_le_bytes();
            while bytes.last() == Some(&0) {
                bytes.pop();
            }
            Self::BigNatLit(bytes)
        }
    }
}

#[derive(Debug)]
pub struct EvalEngine {
    pub plain_way: bool,
    closed_values: HashMap<Tm, Val>,
    pub closed_hits: u64,
    pub closed_misses: u64,
}

impl EvalEngine {
    pub fn new(plain_way: bool) -> Self {
        Self {
            plain_way,
            closed_values: HashMap::new(),
            closed_hits: 0,
            closed_misses: 0,
        }
    }

    pub fn eval(
        &mut self,
        arena: &TermArena,
        env: &[Val],
        tm: Tm,
        meter: &mut Meter,
    ) -> Result<Val, JudgeStop> {
        meter.tick(1)?;
        meter.enter_depth()?;
        let res = self.eval_inner(arena, env, tm, meter);
        meter.exit_depth();
        res
    }

    fn eval_inner(
        &mut self,
        arena: &TermArena,
        env: &[Val],
        tm: Tm,
        meter: &mut Meter,
    ) -> Result<Val, JudgeStop> {
        if env.is_empty() && !self.plain_way {
            if let Some(cached) = self.closed_values.get(&tm) {
                self.closed_hits += 1;
                return Ok(cached.clone());
            }
            self.closed_misses += 1;
        }
        let val = match arena.get(tm) {
            TermNode::Var(ix) => {
                let idx = *ix as usize;
                if idx >= env.len() {
                    return Err(JudgeStop::Refusal(No::UnboundVariable));
                }
                env[env.len() - 1 - idx].clone()
            }
            TermNode::Type(lvl) => Val::Type(*lvl),
            TermNode::NatLit(n) => Val::NatLit(*n),
            TermNode::BigNatLit(bytes) => {
                if bytes.len() > MAX_BIGUINT_LIMBS * 4 {
                    return Err(JudgeStop::Limit(Limit::Memory));
                }
                let big = BigUint::from_le_bytes(bytes);
                Val::from_biguint(&big)
            }
            TermNode::NatBin(op, a, b) => {
                let va = self.eval(arena, env, *a, meter)?;
                let vb = self.eval(arena, env, *b, meter)?;
                if let (Some(ba), Some(bb)) = (va.as_biguint(), vb.as_biguint()) {
                    let res = eval_nat_op(*op, &ba, &bb, meter)?;
                    Val::from_biguint(&res)
                } else {
                    Val::NeutralNatBin(*op, Box::new(va), Box::new(vb))
                }
            }
            TermNode::NatTy => Val::NatTy,
            TermNode::EmptyTy => Val::EmptyTy,
            TermNode::Pi(dom, cod) => {
                let d = self.eval(arena, env, *dom, meter)?;
                Val::Pi(Box::new(d), env.to_vec(), *cod)
            }
            TermNode::Lam(body) => Val::Lam(env.to_vec(), *body),
            TermNode::App(f, a) => {
                let fv = self.eval(arena, env, *f, meter)?;
                let av = self.eval(arena, env, *a, meter)?;
                self.apply(arena, fv, av, meter)?
            }
            TermNode::Let(def, body) => {
                let dv = self.eval(arena, env, *def, meter)?;
                let mut next_env = env.to_vec();
                next_env.push(dv);
                self.eval(arena, &next_env, *body, meter)?
            }
            TermNode::Ann(inner, _) => self.eval(arena, env, *inner, meter)?,
            TermNode::RecTy(fields) => {
                let mut out = Vec::with_capacity(fields.len());
                for (k, t) in fields {
                    out.push((k.clone(), self.eval(arena, env, *t, meter)?));
                }
                Val::RecTy(out)
            }
            TermNode::RecVal(fields) => {
                let mut out = Vec::with_capacity(fields.len());
                for (k, t) in fields {
                    out.push((k.clone(), self.eval(arena, env, *t, meter)?));
                }
                Val::RecVal(out)
            }
            TermNode::Proj(base, label) => {
                let bv = self.eval(arena, env, *base, meter)?;
                match bv {
                    Val::RecVal(fields) => {
                        if let Some((_, v)) = fields.into_iter().find(|(k, _)| k == label) {
                            v
                        } else {
                            return Err(JudgeStop::Refusal(No::InvalidRecordType));
                        }
                    }
                    other => Val::NeutralProj(Box::new(other), label.clone()),
                }
            }
            TermNode::Sub(ty, face_top, boundary) => {
                let tv = self.eval(arena, env, *ty, meter)?;
                let bv = self.eval(arena, env, *boundary, meter)?;
                Val::Sub(Box::new(tv), *face_top, Box::new(bv))
            }
            TermNode::InS(v) => Val::InS(Box::new(self.eval(arena, env, *v, meter)?)),
            TermNode::OutS(v) => match self.eval(arena, env, *v, meter)? {
                Val::InS(inner) => *inner,
                other => Val::NeutralOutS(Box::new(other)),
            },
        };
        if env.is_empty() && !self.plain_way {
            self.closed_values.insert(tm, val.clone());
        }
        Ok(val)
    }

    pub fn apply(
        &mut self,
        arena: &TermArena,
        f: Val,
        arg: Val,
        meter: &mut Meter,
    ) -> Result<Val, JudgeStop> {
        meter.tick(1)?;
        match f {
            Val::Lam(mut cenv, body) => {
                cenv.push(arg);
                self.eval(arena, &cenv, body, meter)
            }
            other => Ok(Val::NeutralApp(Box::new(other), Box::new(arg))),
        }
    }
}
