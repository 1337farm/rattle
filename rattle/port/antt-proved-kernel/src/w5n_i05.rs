#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    use crate::w5n_i01::{wire_uint, Advice, KernelErr, KernelMode, Level};
    use crate::w5n_i02::{ends_on, unpack_bytecode, Cof};
    use crate::w5n_i03::{KernelSession, ATOMS_MARK};
    use crate::w5n_i04::KernelWorkload;

    #[test]
    fn inv1_universe_level_never_wraps_and_wire_uint_refuses_overflow() {
        let mut adv = Advice::new(1000);
        let max_lvl = Level::constant(u64::MAX);
        assert_eq!(max_lvl.succ(KernelMode::ZeroAllocHot, &mut adv), Err(KernelErr::LevelOverflow));

        let near_max = Level::constant(u64::MAX - 1);
        let s = near_max.succ(KernelMode::ZeroAllocHot, &mut adv).unwrap();
        assert!(!Level::at_most(&s, &near_max));

        let overflow = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02];
        let mut at = 0;
        assert_eq!(wire_uint(&overflow, &mut at), Err(KernelErr::NoFrame));
    }

    #[test]
    fn inv2_monotonic_non_wrapping_gas_budget() {
        let mut adv = Advice::new(100);
        assert!(adv.tick(50).is_ok());
        assert_eq!(adv.tick(u64::MAX), Err(KernelErr::GasLimit(2)));
        assert!(adv.spent >= 50);
    }

    #[test]
    fn inv3_memo_isolation_across_cofibration_and_draft_stage() {
        let mut adv = Advice::new(1000);
        let mut sess = KernelSession::new(false);
        // Under face cx = 3, terms 10 and 9 differ by 3 -> equal under face 3
        assert!(sess.check_equal(3, ATOMS_MARK, 10, 9, &mut adv).unwrap());
        // Under disjoint/weaker face cx = 0, must NOT hit cached equality!
        assert!(!sess.check_equal(0, ATOMS_MARK, 10, 9, &mut adv).unwrap());

        // Temporary stage flushes memo even when closure returns Err
        let res: Result<(), KernelErr> = sess.at_stage(7, |s| {
            let _ = s.check_equal(3, ATOMS_MARK, 10, 9, &mut adv)?;
            Err(KernelErr::GasLimit(2))
        });
        assert_eq!(res, Err(KernelErr::GasLimit(2)));
        assert_eq!(sess.draft_stage, 0);
        assert!(sess.memo_equal.is_empty());
    }

    #[test]
    fn inv4_height_acyclicity_trusted_rejection_and_bytecode_validation() {
        let mut sess = KernelSession::new(false);
        // Trusted frames rejected when disallowed
        assert_eq!(sess.admit_item(0, 1, &[], false, true), Err(KernelErr::TrustedRejected));
        assert!(sess.admit_item(0, 5, &[], false, false).is_ok());
        // Cyclic or non-increasing height rejected
        assert_eq!(sess.admit_item(1, 5, &[0], false, false), Err(KernelErr::InvalidHeight));
        assert_eq!(sess.admit_item(1, 4, &[0], false, false), Err(KernelErr::InvalidHeight));
        // Gift cannot raise existing height
        assert_eq!(sess.admit_item(0, 6, &[], true, false), Err(KernelErr::InvalidHeight));
        assert!(sess.admit_item(0, 5, &[], true, false).is_ok());

        // Malformed bytecode (empty, underflow, extra kids) rejected
        let mut adv = Advice::new(1000);
        assert_eq!(unpack_bytecode(&[], KernelMode::ZeroAllocHot, &mut adv), Err(KernelErr::MalformedBytecode));
        assert_eq!(unpack_bytecode(&[3], KernelMode::ZeroAllocHot, &mut adv), Err(KernelErr::MalformedBytecode));
    }

    #[test]
    fn inv5_untrusted_advice_reverification() {
        // Duplicate record labels rejected
        assert_eq!(
            KernelSession::check_distinct_labels(&[10, 10], &[0, 1]),
            Err(KernelErr::InvalidRecordType)
        );
        // Corrupted order rejected
        assert_eq!(
            KernelSession::check_distinct_labels(&[10, 20], &[0, 0]),
            Err(KernelErr::InvalidRecordType)
        );
        assert!(KernelSession::check_distinct_labels(&[20, 10], &[1, 0]).is_ok());

        // Unsatisfiable EXT boundary rejected
        let mut adv = Advice::new(1000);
        let unsat = Cof::And(Box::new(Cof::Eq(2, 0)), Box::new(Cof::Eq(2, 1)));
        assert_eq!(ends_on(&unsat, 1, KernelMode::ZeroAllocHot, &mut adv).unwrap(), None);
        assert_eq!(
            KernelSession::check_own_faces(&unsat, 1, &[false]),
            Err(KernelErr::ExtBoundaryScope)
        );

        // Malformed load plan rejected
        assert_eq!(
            KernelSession::validate_load_plan(2, &[0, 1], &[0]),
            Err(KernelErr::MalformedPlan)
        );

        // Sealed definition cannot open under outermost set == 0
        let mut sess = KernelSession::new(false);
        sess.sealed_defs.push(42);
        assert_eq!(sess.can_open(42, 0), Err(KernelErr::SealedDefinition));
    }

    #[test]
    fn abba_wp5n_exact_parity() {
        let w = KernelWorkload::generate();
        let sum_a = w.run(KernelMode::Baseline, 4);
        let sum_b = w.run(KernelMode::ZeroAllocHot, 4);
        assert_eq!(sum_a, sum_b);
    }
}
