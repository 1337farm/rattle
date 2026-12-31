//! W3-I23: Unit tests — AtomicIndex & ByteInterner.
#[cfg(test)]
mod tests {
    use crate::w3_i02::{hash_bytes_u64, AtomicIndex, IndexError};
    use crate::w3_i18::ByteInterner;

    #[test]
    fn unit_atomic_index_and_interner() {
        assert_eq!(AtomicIndex::with_capacity(0).unwrap_err(), IndexError::ZeroCapacity);
        let idx = AtomicIndex::with_capacity(32).expect("valid index");
        let h = hash_bytes_u64(b"rattle-core");
        assert_eq!(idx.get_or_insert_with(h, 0, |_| false), Ok(0));
        assert_eq!(idx.get_or_insert_with(h, 1, |id| id == 0), Ok(0));
        assert_eq!(idx.lookup_with(h, |id| id == 0), Some(0));
        assert_eq!(idx.len(), 1);

        let mut interner = ByteInterner::new(8, 8, 64).expect("interner");
        let id_a = interner.intern(b"alpha").expect("a");
        let id_b = interner.intern(b"beta").expect("b");
        let id_a2 = interner.intern(b"alpha").expect("a2");
        assert_eq!(id_a, id_a2);
        assert_ne!(id_a, id_b);
        assert_eq!(interner.get(id_b), Some(b"beta".to_vec()));
        assert_eq!(interner.len(), 2);
    }
}
