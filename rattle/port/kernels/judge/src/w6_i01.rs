//! W6-I01: Unconditional `audit` invariant verifier (`holds_no_more`, `names_no_more`, zero silent truncation).

use crate::w6_i15::{TermArena, TermNode, Tm};
use crate::w6_i20::{JudgeStop, No};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuditReport {
    pub nodes_checked: usize,
    pub leaks_detected: u32,
}

/// Unconditionally walks every reachable node in `tm` verifying all De Bruijn variables
/// are strictly `< env_depth`. Never silently truncates!
pub fn audit_term_scope(arena: &TermArena, tm: Tm, env_depth: u32) -> Result<AuditReport, JudgeStop> {
    let mut checked = 0usize;
    let mut stack = vec![(tm, env_depth)];
    while let Some((cur, depth)) = stack.pop() {
        checked += 1;
        match arena.get(cur) {
            TermNode::Var(ix) => {
                if *ix >= depth {
                    return Err(JudgeStop::Refusal(No::AuditViolation));
                }
            }
            TermNode::Type(_) | TermNode::NatLit(_) | TermNode::NatTy | TermNode::EmptyTy => {}
            TermNode::Pi(dom, cod) => {
                stack.push((*dom, depth));
                stack.push((*cod, depth.saturating_add(1)));
            }
            TermNode::Lam(body) => stack.push((*body, depth.saturating_add(1))),
            TermNode::App(f, a) => {
                stack.push((*f, depth));
                stack.push((*a, depth));
            }
            TermNode::Let(def, body) => {
                stack.push((*def, depth));
                stack.push((*body, depth.saturating_add(1)));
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
