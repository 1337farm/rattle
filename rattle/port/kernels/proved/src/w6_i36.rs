//! `WP-6 T2` proved-kernel slice `w6_i36`: Gift signature compatibility predicate.

use crate::w6_i21::SessionItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice36 { pub index: u32 }
impl ProvedKernelSlice36 { pub const fn new() -> Self { Self { index: 36 } } }
impl Default for ProvedKernelSlice36 { fn default() -> Self { Self::new() } }

#[must_use]
pub fn signature_matches(item: &SessionItem, arity: u32, ty_digest: u64) -> bool {
    item.arity == arity && item.ty_digest == ty_digest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::w6_i21::BodyKind;
    #[test]
    fn signature_predicate_checks_arity_and_digest() {
        let item = SessionItem { id: 1, arity: 2, ty_digest: 42, body: BodyKind::Axiom, trusted: false, height: 1, deps: vec![] };
        assert!(signature_matches(&item, 2, 42));
        assert!(!signature_matches(&item, 1, 42));
        assert!(!signature_matches(&item, 2, 99));
    }
}
