#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    use std::hash::{Hash, Hasher};

    use crate::w4_i01::{
        ix_at, raised, FixedHasher, Ix, Name, Resource, StackBudget, TermsMode, TmId, IDS_END,
        LEVEL_LIMIT,
    };
    use crate::w4_i02::{InlineBuf, Level, LevelParam};
    use crate::w4_i03::{Fields, PublishedItems, PublishedRow, Sees, Terms, Tm};
    use crate::w4_i04::run_wp4_workload;

    #[test]
    fn inv1_debruijn_non_wrapping_and_recty_vs_rec_shift() {
        assert_eq!(raised(u32::MAX, 1), Err(Resource::IndexOverflow));
        assert_eq!(ix_at(4, 4), Err(Resource::IndexOverflow));
        assert_eq!(ix_at(4, 5), Err(Resource::IndexOverflow));
        assert_eq!(ix_at(4, 3), Ok(0));

        let mut terms = Terms::new(TermsMode::FastIntern);
        let v0 = terms.add(Tm::Var(Ix(0))).unwrap();
        let v1 = terms.add(Tm::Var(Ix(1))).unwrap();
        let start = terms.field_items.len() as u32;
        terms.field_items.push(v0);
        terms.field_items.push(v1);
        let recty = terms.add(Tm::RecTy(Fields { start, len: 2 })).unwrap();
        assert_eq!(terms.shift(recty, 0, 0).unwrap(), recty);

        // Under RecTy at cutoff=0, field 0 shifts at cutoff 0 (v0 -> v5), field 1 shifts at cutoff 1 (v1 -> v6)
        let shifted_rt = terms.shift(recty, 0, 5).unwrap();
        if let Some(Tm::RecTy(f)) = terms.get(shifted_rt) {
            assert_eq!(terms.get(terms.field_items[f.start as usize]), Some(Tm::Var(Ix(5))));
            assert_eq!(terms.get(terms.field_items[f.start as usize + 1]), Some(Tm::Var(Ix(6))));
        } else {
            panic!("expected RecTy");
        }
    }

    #[test]
    fn inv2_dag_acyclicity_and_scratch_isolation() {
        let mut terms = Terms::new(TermsMode::FastIntern);
        assert_eq!(terms.add(Tm::Lam(Name(0), TmId(0))), Err(Resource::CycleOrDangling));

        let sc = terms.add_scratch(Tm::CofTop).unwrap();
        assert_eq!(terms.get(sc), Some(Tm::CofTop));
        terms.reset_scratch();
        // Old scratch ID resolves to None and is never reused
        assert_eq!(terms.get(sc), None);
        let sc2 = terms.add_scratch(Tm::CofTop).unwrap();
        assert_ne!(sc, sc2);
    }

    #[test]
    fn inv3_saturated_level_normal_form_and_inline_vs_spilled_eq() {
        let l = Level::from_summands(1, &[(LevelParam(2), 5), (LevelParam(1), 3), (LevelParam(2), 4)]).unwrap();
        assert!(l.is_normal_form());
        assert_eq!(l.constant, 5);
        assert_eq!(l.params.as_slice(), &[(LevelParam(1), 3), (LevelParam(2), 5)]);
        assert_eq!(Level::constant(LEVEL_LIMIT + 1), None);
        assert_eq!(l.plus(LEVEL_LIMIT), None);

        let inline = Level {
            constant: 3,
            params: InlineBuf::Inline { len: 1, first: (LevelParam(1), 2) },
        };
        let spilled = Level {
            constant: 3,
            params: InlineBuf::Spilled(vec![(LevelParam(1), 2)]),
        };
        assert_eq!(inline, spilled);
        let mut h1 = FixedHasher::new();
        let mut h2 = FixedHasher::new();
        inline.hash(&mut h1);
        spilled.hash(&mut h2);
        assert_eq!(h1.finish(), h2.finish());
    }

    #[test]
    fn inv4_published_items_visibility_owing_and_ids_end() {
        let items = PublishedItems {
            rows: vec![
                PublishedRow { item: TmId(1), then: Some((10, TmId(2))), mark: 0 },
                PublishedRow { item: TmId(3), then: None, mark: 7 },
            ],
            owing: vec![],
        };
        let sees_early = Sees { own: 5, also: 7, bound: 1, nodes: 5 };
        assert_eq!(items.get(0, sees_early), Some(TmId(1)));
        assert_eq!(items.get(1, sees_early), None); // id == bound hidden
        assert_eq!(items.get(IDS_END, sees_early), None);

        let sees_late = Sees { own: 7, also: 0, bound: 0, nodes: 10 };
        assert_eq!(items.get(0, sees_late), Some(TmId(2)));
        assert_eq!(items.get(1, sees_late), Some(TmId(3)));
    }

    #[test]
    fn inv5_length_framed_hasher_stack_budget_and_iterative_cof_fold() {
        let mut h1 = FixedHasher::new();
        let mut h2 = FixedHasher::new();
        h1.write(&[1]);
        h2.write(&[1, 0]);
        assert_ne!(h1.finish(), h2.finish());

        let mut sb = StackBudget::new(2);
        assert!(sb.enter().is_ok());
        assert!(sb.enter().is_ok());
        assert_eq!(sb.enter(), Err(Resource::Stack));
        assert!(!StackBudget::UNLIMITED.exhausted());

        let mut terms = Terms::new(TermsMode::FastIntern);
        let mut cur = terms.add(Tm::CofTop).unwrap();
        for _ in 0..5_000 {
            let top = terms.add(Tm::CofTop).unwrap();
            cur = terms.add(Tm::CofAnd(cur, top)).unwrap();
        }
        assert_eq!(terms.fold_cof_by_loop(cur), 10_001);
    }

    #[test]
    fn abba_wp4_exact_parity() {
        let sum_a = run_wp4_workload(TermsMode::Baseline);
        let sum_b = run_wp4_workload(TermsMode::FastIntern);
        assert_eq!(sum_a, sum_b);
    }
}
