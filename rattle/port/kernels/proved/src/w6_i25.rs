//! `WP-6 T2` proved-kernel slice `w6_i25`: Deterministic seal registry with task isolation.

use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice25 { pub index: u32 }
impl ProvedKernelSlice25 { pub const fn new() -> Self { Self { index: 25 } } }
impl Default for ProvedKernelSlice25 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SealRegistry {
    sealed_ids: BTreeSet<u32>,
}

impl SealRegistry {
    #[must_use]
    pub fn new() -> Self { Self::default() }
    pub fn seal(&mut self, id: u32) -> bool { self.sealed_ids.insert(id) }
    #[must_use]
    pub fn is_sealed(&self, id: u32) -> bool { self.sealed_ids.contains(&id) }
    pub fn unseal(&mut self, id: u32, lawful: bool) -> bool {
        lawful && self.sealed_ids.remove(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seal_registry_requires_lawful_unseal() {
        let mut r = SealRegistry::new();
        assert!(r.seal(7));
        assert!(!r.unseal(7, false));
        assert!(r.is_sealed(7));
        assert!(r.unseal(7, true));
        assert!(!r.is_sealed(7));
    }
}
