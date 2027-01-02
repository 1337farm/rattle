//! `WP-6 T2` proved-kernel slice `w6_i29`: Monotonic `DraftId` / `LastingId` allocator.

use crate::w6_i21::{DraftId, LastingId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice29 { pub index: u32 }
impl ProvedKernelSlice29 { pub const fn new() -> Self { Self { index: 29 } } }
impl Default for ProvedKernelSlice29 { fn default() -> Self { Self::new() } }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IdAllocator {
    next_draft: u32,
    next_lasting: u32,
}

impl IdAllocator {
    #[must_use]
    pub const fn new() -> Self { Self { next_draft: 0, next_lasting: 0 } }
    pub fn alloc_draft(&mut self) -> Option<DraftId> {
        let id = self.next_draft;
        self.next_draft = self.next_draft.checked_add(1)?;
        Some(DraftId(id))
    }
    pub fn alloc_lasting(&mut self) -> Option<LastingId> {
        let id = self.next_lasting;
        self.next_lasting = self.next_lasting.checked_add(1)?;
        Some(LastingId(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn id_allocator_monotonic_and_checked() {
        let mut a = IdAllocator::new();
        assert_eq!(a.alloc_draft(), Some(DraftId(0)));
        assert_eq!(a.alloc_draft(), Some(DraftId(1)));
        assert_eq!(a.alloc_lasting(), Some(LastingId(0)));
    }
}
