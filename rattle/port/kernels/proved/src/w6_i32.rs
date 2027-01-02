//! `WP-6 T2` proved-kernel slice `w6_i32`: Deterministic theorem export manifest.

use crate::w6_i21::SessionItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice32 { pub index: u32 }
impl ProvedKernelSlice32 { pub const fn new() -> Self { Self { index: 32 } } }
impl Default for ProvedKernelSlice32 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportEntry {
    pub id: u32,
    pub arity: u32,
    pub ty_digest: u64,
    pub trusted: bool,
}

#[must_use]
pub fn build_export_manifest(items: &[SessionItem]) -> Vec<ExportEntry> {
    let mut out: Vec<ExportEntry> = items
        .iter()
        .map(|i| ExportEntry { id: i.id, arity: i.arity, ty_digest: i.ty_digest, trusted: i.trusted })
        .collect();
    out.sort_by_key(|e| e.id);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::w6_i21::BodyKind;
    #[test]
    fn export_manifest_sorts_by_id() {
        let items = vec![
            SessionItem { id: 9, arity: 0, ty_digest: 2, body: BodyKind::Axiom, trusted: false, height: 1, deps: vec![] },
            SessionItem { id: 2, arity: 1, ty_digest: 1, body: BodyKind::Axiom, trusted: false, height: 1, deps: vec![] },
        ];
        let m = build_export_manifest(&items);
        assert_eq!(m.iter().map(|e| e.id).collect::<Vec<_>>(), vec![2, 9]);
    }
}
