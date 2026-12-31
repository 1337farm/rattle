//! W3-I33: Unit tests — Lazy commit accounting.
#[cfg(test)]
mod tests {
    use crate::w3_i01::AppendVec;
    use crate::w3_i04::ReservationModel;
    use crate::w3_i12::lazy_commit_through;
    use crate::w3_i13::check_memory_invariants;

    #[test]
    fn unit_lazy_commit_progression() {
        let mut rm = ReservationModel::new(4096, 8);
        assert_eq!(lazy_commit_through(&mut rm, 2), 3 * 4096);
        let (mut w, _r) = AppendVec::<u64>::new(4, 4).expect("av").split();
        let before = check_memory_invariants(&w).expect("inv");
        assert_eq!(before.committed_chunks, 0);
        assert!(before.sound);
        for i in 0..5u64 {
            w.push(i).expect("push");
        }
        let after = check_memory_invariants(&w).expect("inv");
        assert_eq!(after.committed_chunks, 2);
        assert!(after.sound);
    }
}
