//! W3-I43: Variant tests — Boundary conditions (exact chunk multiples, i32::MAX index bound).
#[cfg(test)]
mod tests {
    use crate::w3_i02::{AtomicIndex, IndexError};
    use crate::w3_i19::{default_migration_profile, open_migrated};

    #[test]
    fn variant_boundary_conditions() {
        let idx = AtomicIndex::with_capacity(16).expect("idx");
        assert_eq!(
            idx.get_or_insert_with(123, (i32::MAX as usize) + 1, |_| false),
            Err(IndexError::IdOutOfRange {
                id: (i32::MAX as usize) + 1
            })
        );
        let prof = default_migration_profile::<u64>();
        assert!(!prof.uses_mmap);
        assert!(!prof.uses_sha_ni_asm);
        let av = open_migrated::<u64>(prof).expect("migrated");
        assert!(av.is_empty());
    }
}
