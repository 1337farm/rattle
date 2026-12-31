//! W6-I11: `Kernel`, `Door`, and deterministic `JudgeReceipt` emission.

use crate::w6_i01::audit_term_scope;
use crate::w6_i03::{Context, TypeChecker};
use crate::w6_i12::Val;
use crate::w6_i15::{TermArena, Tm};
use crate::w6_i18::LevelArena;
use crate::w6_i20::{JudgeStop, Meter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgeReceipt {
    pub accepted: bool,
    pub steps_spent: u64,
    pub audit_nodes_checked: usize,
    pub audit_leaks_detected: u32,
    pub memo_hits: u64,
    pub memo_misses: u64,
}

#[derive(Debug)]
pub struct Kernel {
    pub seed: u64,
    pub plain_way: bool,
}

impl Kernel {
    pub const fn open(seed: u64, plain_way: bool) -> Self {
        Self { seed, plain_way }
    }

    pub fn connect(&self) -> Door {
        Door {
            checker: TypeChecker::new(self.plain_way),
        }
    }
}

#[derive(Debug)]
pub struct Door {
    pub checker: TypeChecker,
}

impl Door {
    pub fn judge_equal(
        &mut self,
        arena: &TermArena,
        _levels: &mut LevelArena,
        cx: &Context,
        ty: Option<&Val>,
        a: Tm,
        b: Tm,
        meter: &mut Meter,
    ) -> Result<JudgeReceipt, JudgeStop> {
        let rep_a = audit_term_scope(arena, a, cx.env.len() as u32)?;
        let rep_b = audit_term_scope(arena, b, cx.env.len() as u32)?;
        let va = self.checker.eval.eval(arena, &cx.env, a, meter)?;
        let vb = self.checker.eval.eval(arena, &cx.env, b, meter)?;
        let eq = self.checker.conv.equal(
            arena,
            &mut self.checker.eval,
            cx.face_tag,
            cx.env.len() as u32,
            ty,
            &va,
            &vb,
            meter,
        )?;
        Ok(JudgeReceipt {
            accepted: eq,
            steps_spent: meter.spent(),
            audit_nodes_checked: rep_a.nodes_checked + rep_b.nodes_checked,
            audit_leaks_detected: rep_a.leaks_detected + rep_b.leaks_detected,
            memo_hits: self.checker.conv.pairs.hits + self.checker.eval.closed_hits,
            memo_misses: self.checker.conv.pairs.misses + self.checker.eval.closed_misses,
        })
    }
}
