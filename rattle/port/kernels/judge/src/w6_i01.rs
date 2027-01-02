//! W6-I01: Unconditional `audit` invariant verifier (`holds_no_more`, `names_no_more`, zero silent truncation).

use std::collections::HashMap;

use crate::w6_i15::{TermArena, TermNode, Tm};
use crate::w6_i20::{JudgeStop, Limit, Meter, No};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuditReport {
    pub nodes_checked: usize,
    pub leaks_detected: u32,
}

/// Unconditionally walks every reachable node in `tm` verifying all De Bruijn variables
/// are strictly `< env_depth`, DAG-memoized to prevent exponential blowup.
pub fn audit_term_scope(arena: &TermArena, tm: Tm, env_depth: u32) -> Result<AuditReport, JudgeStop> {
    let mut unlimited = Meter::new(u64::MAX / 8, u32::MAX);
    audit_term_scope_metered(arena, tm, env_depth, &mut unlimited)
}

/// Metered, DAG-memoized scope audit: a term verified at `prev_depth` is guaranteed safe
/// at every `depth >= prev_depth`, preventing `2^N` blowup on shared DAGs.
pub fn audit_term_scope_metered(
    arena: &TermArena,
    tm: Tm,
    env_depth: u32,
    meter: &mut Meter,
) -> Result<AuditReport, JudgeStop> {
    let mut checked = 0usize;
    let mut min_verified_depth: HashMap<Tm, u32> = HashMap::new();
    let mut stack = vec![(tm, env_depth)];
    while let Some((cur, depth)) = stack.pop() {
        if let Some(&prev_depth) = min_verified_depth.get(&cur) {
            if prev_depth <= depth {
                continue;
            }
        }
        meter.tick(1)?;
        min_verified_depth.insert(cur, depth);
        checked += 1;
        match arena.get(cur) {
            TermNode::Var(ix) => {
                if *ix >= depth {
                    return Err(JudgeStop::Refusal(No::AuditViolation));
                }
            }
            TermNode::Type(_)
            | TermNode::NatLit(_)
            | TermNode::BigNatLit(_)
            | TermNode::NatTy
            | TermNode::EmptyTy => {}
            TermNode::Pi(dom, cod) => {
                let next = depth.checked_add(1).ok_or(JudgeStop::Limit(Limit::Stack))?;
                stack.push((*dom, depth));
                stack.push((*cod, next));
            }
            TermNode::Lam(body) => {
                let next = depth.checked_add(1).ok_or(JudgeStop::Limit(Limit::Stack))?;
                stack.push((*body, next));
            }
            TermNode::App(f, a) | TermNode::Ann(f, a) | TermNode::NatBin(_, f, a) => {
                stack.push((*f, depth));
                stack.push((*a, depth));
            }
            TermNode::Let(def, body) => {
                let next = depth.checked_add(1).ok_or(JudgeStop::Limit(Limit::Stack))?;
                stack.push((*def, depth));
                stack.push((*body, next));
            }
            TermNode::RecTy(fields) | TermNode::RecVal(fields) => {
                for (_, ft) in fields {
                    stack.push((*ft, depth));
                }
            }
            TermNode::Proj(base, _) | TermNode::InS(base) | TermNode::OutS(base) => {
                stack.push((*base, depth));
            }
            TermNode::Sub(ty, _, val) => {
                stack.push((*ty, depth));
                stack.push((*val, depth));
            }
        }
    }
    Ok(AuditReport {
        nodes_checked: checked,
        leaks_detected: 0,
    })
}
