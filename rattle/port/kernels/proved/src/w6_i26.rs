//! `WP-6 T2` proved-kernel slice `w6_i26`: Axiom & trusted-item budget enforcement.

use crate::w6_i21::{BodyKind, SessionItem};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice26 { pub index: u32 }
impl ProvedKernelSlice26 { pub const fn new() -> Self { Self { index: 26 } } }
impl Default for ProvedKernelSlice26 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AxiomBudget {
    pub max_axioms: usize,
    pub max_trusted: usize,
}

#[must_use]
pub fn check_axiom_budget(items: &[SessionItem], budget: AxiomBudget) -> bool {
    let axioms = items.iter().filter(|i| matches!(i.body, BodyKind::Axiom)).count();
    let trusted = items.iter().filter(|i| i.trusted).count();
    axioms <= budget.max_axioms && trusted <= budget.max_trusted
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn axiom_budget_caps_trusted_items() {
        let it = SessionItem { id: 1, arity: 0, ty_digest: 1, body: BodyKind::Axiom, trusted: true, height: 1, deps: vec![] };
        assert!(check_axiom_budget(&[it.clone()], AxiomBudget { max_axioms: 1, max_trusted: 1 }));
        assert!(!check_axiom_budget(&[it], AxiomBudget { max_axioms: 0, max_trusted: 1 }));
    }
}
