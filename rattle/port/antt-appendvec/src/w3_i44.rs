//! W3-I44: Mutation tests — Verify critical invariants detect deliberate mutations.
#[cfg(test)]
mod tests {
    use crate::w3_i01::AppendVec;
    use crate::w3_i04::sha256_digest;
    use crate::w3_i20::Checkpoint;

    #[test]
    fn mutation_detection_gates() {
        // Flipping a single bit in SHA-256 input must change digest
        let d1 = sha256_digest(b"rattle-mutation-a");
        let d2 = sha256_digest(b"rattle-mutation-b");
        assert_ne!(d1, d2);

        // Checkpoint regression must be detected
        let cp = Checkpoint::capture(10);
        assert!(cp.is_prefix_of(10));
        assert!(cp.is_prefix_of(15));
        assert!(!cp.is_prefix_of(9));

        // Out-of-bounds read must return None, never stale data
        let (mut w, r) = AppendVec::<u64>::new(2, 2).expect("av").split();
        w.push(42).expect("push");
        assert_eq!(r.try_get(0), Some(42));
        assert_eq!(r.try_get(1), None);
    }
}
