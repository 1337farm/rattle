//! W3-I40: Chaos tests — Memory pressure & capacity exhaustion recovery.
#[cfg(test)]
mod tests {
    use crate::w3_i01::{AppendVec, AppendVecError};
    use crate::w3_i15::StorageError;
    use crate::w3_i16::diagnose_storage_error;

    #[test]
    fn chaos_capacity_exhaustion_leaves_prefix_intact() {
        let (mut w, r) = AppendVec::<u64>::new(4, 3).expect("av").split();
        for i in 0..12u64 {
            w.push(i).expect("push");
        }
        for _ in 0..10 {
            let err = w.push(99).unwrap_err();
            assert_eq!(err, AppendVecError::CapacityExhausted { capacity: 12 });
            let diag = diagnose_storage_error(&StorageError::from(err));
            assert_eq!(diag.code, "AV-E004");
        }
        assert_eq!(r.len(), 12);
        for i in 0..12 {
            assert_eq!(r.try_get(i), Some(i as u64));
        }
    }
}
