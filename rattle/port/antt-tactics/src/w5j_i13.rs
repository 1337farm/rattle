//! `WP-5j` tactic slice `w5j_i13`: ApplySpine.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticSlice13 { pub index: u32 }
impl TacticSlice13 { pub const fn new() -> Self { Self { index: 13 } } }
impl Default for TacticSlice13 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn apply_spine(mut f: crate::w5j_i02::ProofTerm, args: &[crate::w5j_i02::ProofTerm]) -> crate::w5j_i02::ProofTerm {
    for a in args { f = crate::w5j_i02::ProofTerm::App(Box::new(f), Box::new(a.clone())); } f
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_w5j_i13() {
        assert_eq!(TacticSlice13::new().index, 13);
        let t = apply_spine(crate::w5j_i02::ProofTerm::Var(0), &[crate::w5j_i02::ProofTerm::Var(1)]); assert_eq!(crate::w5j_i11::count_apps(&t), 1);
    }
}
