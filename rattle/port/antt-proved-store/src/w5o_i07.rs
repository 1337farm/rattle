//! W5o-I07: Unit tests — Memo BRIEF near cache, inline Cells exclusivity, spilt fallback, and ABA reset protection.

#[cfg(test)]
mod tests {
    use crate::w5o_i02::{Heap, BRIEF, FVAR, NAT};
    use crate::w5o_i06::{StoreError, T};

    #[test]
    fn unit_memo_cells_and_aba_reset() {
        let (mut h, mut m) = Heap::new(false, 1 << 20);
        let a = h.mk(FVAR, 1, &[]).expect("a");
        let k1 = h.mk(FVAR, 2, &[]).expect("k1");
        let k2 = h.mk(FVAR, 3, &[]).expect("k2");
        let v1 = h.mk(NAT, 11, &[]).expect("v1");
        let v2 = h.mk(NAT, 22, &[]).expect("v2");

        // Inline cells exclusivity: k1 claims cell 0, k2 falls back to spilt without clobbering k1
        m.set_cell(&mut h, 0, k1, a, v1);
        m.set_cell(&mut h, 1, k2, a, v2);
        assert_eq!(m.cell(&h, 0, k1, a), v1);
        assert_eq!(m.cell(&h, 1, k2, a), v2);

        // BRIEF near cache + forget() invalidation
        m.put(BRIEF, k1, a, T::NONE, T::NONE, v1);
        assert_eq!(m.get(BRIEF, k1, a, T::NONE, T::NONE), v1);
        m.forget();
        assert_eq!(m.get(BRIEF, k1, a, T::NONE, T::NONE), T::NONE);
        assert_eq!(m.cell(&h, 0, k1, a), T::NONE);

        // Reset bumps generation and rejects stale ABA handles
        let old_gen = a.generation();
        h.reset(&mut m, 1 << 20).expect("reset task heap");
        assert!(!h.owns(a));
        assert_eq!(
            h.arena.get_record(a).unwrap_err(),
            StoreError::StaleGeneration {
                expected: old_gen + 1,
                got: old_gen
            }
        );
    }
}
