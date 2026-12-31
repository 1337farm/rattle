#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    use crate::w5m_i01::{
        AtomFlags, BigNat, DeferredArg, EvalMode, Index, Level, Limit, Meter, Val,
        ATOMS_OVERFLOW_BIT, EXACT_ATOMS,
    };
    use crate::w5m_i02::{DimTarget, Exact, Subst};
    use crate::w5m_i03::ScopeStore;
    use crate::w5m_i04::{atoms_in, subst_restrict, Tm};
    use crate::w5m_i05::EvalEngine;
    use crate::w5m_i06::ValuesWorkload;

    #[test]
    fn inv1_atoms_in_full_binder_stack_fixes_shadowing_bug() {
        // Under binders [1, 2], atom 1 is bound even though bound.last() == 2;
        // under binders [3, 2], atom 1 is FREE!
        let inner = Tm::pair(Tm::Atom(1), Tm::Atom(2));
        assert_eq!(atoms_in(&inner, &[1, 2]), Vec::<u32>::new());
        assert_eq!(atoms_in(&inner, &[3, 2]), vec![1]);
    }

    #[test]
    fn inv2_exact_13_flag_folding_and_sorted_subst() {
        assert_eq!(AtomFlags::from_atom(12).0, 1u64 << 12);
        assert_eq!(AtomFlags::from_atom(EXACT_ATOMS).0, ATOMS_OVERFLOW_BIT);
        assert_eq!(AtomFlags::from_atom(99).0, ATOMS_OVERFLOW_BIT);

        let sub = Subst::new(vec![
            (15, DimTarget::One),
            (2, DimTarget::Zero),
            (7, DimTarget::Atom(1)),
            (2, DimTarget::One),
        ]);
        assert!(sub.is_sorted_strictly());
        assert!(sub.dom.intersects(AtomFlags::from_atom(2)));
        assert!(sub.dom.intersects(AtomFlags::from_atom(15)));
    }

    #[test]
    fn inv3_exact_zero_key_and_no_unverified_hash_collision() {
        let mut table: Exact<2> = Exact::with_power_of_two(16);
        assert_eq!(table.get(&[0, 0]), None);
        table.insert([0, 0], 42);
        assert_eq!(table.get(&[0, 0]), Some(42));
        // Distinct key never falsely matches even if probed
        assert_eq!(table.get(&[0, 1]), None);
        table.insert([0, 1], 99);
        assert_eq!(table.get(&[0, 0]), Some(42));
        assert_eq!(table.get(&[0, 1]), Some(99));
    }

    #[test]
    fn inv4_debruijn_boundaries_and_explicit_deferred_arg() {
        for x in [0u64, 12, 13, 62, 63] {
            let depth = 64u64;
            let idx = Level(x).to_index(depth).unwrap();
            let back = idx.to_level(depth).unwrap();
            assert_eq!(back, Level(x));
        }
        assert_eq!(Level(64).to_index(64), None);
        assert_eq!(Index(64).to_level(64), None);

        // Full 64-bit values preserved with zero 31-bit truncation
        let arg = DeferredArg::PutAside {
            env_top: 0x1234_5678_9abc_def0,
            tm: 0xfedc_ba98_7654_3210,
        };
        if let DeferredArg::PutAside { env_top, tm } = arg {
            assert_eq!(env_top, 0x1234_5678_9abc_def0);
            assert_eq!(tm, 0xfedc_ba98_7654_3210);
        } else {
            panic!("expected PutAside");
        }
    }

    #[test]
    fn inv5_deterministic_limit_and_full_shallow_trial_rollback() {
        let mut engine = EvalEngine::new();
        let base_arena = engine.arena.len();
        let base_scopes = engine.scopes.checkpoint();

        let err = engine.shallow_trial(|e| {
            let _ = e.arena.push_words(&[1, 2, 3, 4])?;
            let _ = e.scopes.push(None, Val::new(1, 7));
            e.trace_len += 5;
            Err::<(), Limit>(Limit::StepBudget)
        });
        assert_eq!(err, Err(Limit::StepBudget));
        assert_eq!(engine.arena.len(), base_arena);
        assert_eq!(engine.scopes.checkpoint(), base_scopes);
        assert_eq!(engine.trace_len, 0);

        let bn = BigNat::from_u64(u64::MAX).add_u64(1);
        assert_eq!(bn.low_u64(), 0);
    }

    #[test]
    fn scope_linear_and_skip_exact_parity_across_depth_64() {
        let mut store = ScopeStore::new();
        let mut head = None;
        for d in 0..64u64 {
            head = Some(store.push(head, Val::new(3, d + 100)));
        }
        for idx in 0..64u32 {
            assert_eq!(
                store.lookup(head, idx, EvalMode::Naive),
                store.lookup(head, idx, EvalMode::SkipMemoMask)
            );
        }
        assert_eq!(store.lookup(head, 64, EvalMode::SkipMemoMask), None);
    }

    #[test]
    fn subst_restrict_and_abba_workload_exact_parity() {
        let mut meter = Meter::new(100_000, 64);
        let tm = Tm::pair(Tm::Atom(14), Tm::Nat(7));
        let sub = Subst::new(vec![(14, DimTarget::Zero)]);
        let r_a = subst_restrict(&tm, &sub, EvalMode::Naive, &mut meter).unwrap();
        let r_b = subst_restrict(&tm, &sub, EvalMode::SkipMemoMask, &mut meter).unwrap();
        assert_eq!(r_a, r_b);
        assert_eq!(r_b, Tm::pair(Tm::DimZero, Tm::Nat(7)));

        let workload = ValuesWorkload::generate();
        let sum_a = workload.run(EvalMode::Naive, 256);
        let sum_b = workload.run(EvalMode::SkipMemoMask, 256);
        assert_eq!(sum_a, sum_b);
    }
}
