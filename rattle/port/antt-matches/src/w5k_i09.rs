#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    use crate::w5k_i01::{ConId, DecisionTree, EngineMode, Meter, Open, Pat, PatPlace, Slot, Stop, TypeInfo, Why};
    use crate::w5k_i02::Alive;
    use crate::w5k_i03::{select_next_column, NextColumn};
    use crate::w5k_i05::{cycle_refutation_allowed, heads_invertible, refute_equations, Found, Head, IndexEq};
    use crate::w5k_i06::{decide_absurd_split, resolve_hit_cube_equations, resolve_kept_at, AbsurdDecision, CubeEquation};
    use crate::w5k_i07::{compile_matrix, outcome_checksum};
    use crate::w5k_i08::{generate_benchmark_corpus, run_corpus_checksum};

    fn place(clause: u32, offset: u32) -> PatPlace {
        PatPlace { clause, offset }
    }

    #[test]
    fn inv1_copied_clause_stripped_silently_vs_uncopied_overlap() {
        let slots = vec![Slot(0)];
        let types = vec![TypeInfo::adt(vec![0, 0])];

        // Uncopied shadowed row raises Why::Overlap(1)
        let rows_uncopied = vec![
            Alive::new(0, false, vec![(Slot(0), Pat::Wild, place(0, 0))], EngineMode::SlotBitset),
            Alive::new(1, false, vec![(Slot(0), Pat::Wild, place(1, 0))], EngineMode::SlotBitset),
        ];
        let out_uncopied = compile_matrix(rows_uncopied, slots.clone(), types.clone(), EngineMode::SlotBitset, 10_000, 32);
        assert!(out_uncopied.warnings_or_errors.contains(&Why::Overlap(1)));
        assert_eq!(out_uncopied.stop, Stop::Halted(Why::Overlap(1)));

        // Copied shadowed row stripped silently at leaf, then flagged CoversNothing(1) when 0 leaves reached
        let rows_copied = vec![
            Alive::new(0, false, vec![(Slot(0), Pat::Wild, place(0, 0))], EngineMode::SlotBitset),
            Alive::new(1, true, vec![(Slot(0), Pat::Wild, place(1, 0))], EngineMode::SlotBitset),
        ];
        let out_copied = compile_matrix(rows_copied, slots, types, EngineMode::SlotBitset, 10_000, 32);
        assert!(!out_copied.warnings_or_errors.contains(&Why::Overlap(1)));
        assert!(out_copied.warnings_or_errors.contains(&Why::CoversNothing(1)));
    }

    #[test]
    fn inv2_has_no_part_vs_labeled_empty_record() {
        let unlabeled_empty = Pat::Tuple { labeled: false, fields: vec![] };
        let labeled_empty = Pat::Tuple { labeled: true, fields: vec![] };
        assert!(unlabeled_empty.has_no_part());
        assert!(!labeled_empty.has_no_part());
        assert!(labeled_empty.is_labeled());

        let slots = vec![Slot(0), Slot(1)];
        let types = vec![TypeInfo::tuple(0, false), TypeInfo::adt(vec![0, 0])];
        let rows = vec![
            Alive::new(
                0,
                false,
                vec![
                    (Slot(0), unlabeled_empty, place(0, 0)),
                    (Slot(1), Pat::Con { con: ConId(0), args: vec![] }, place(0, 1)),
                ],
                EngineMode::SlotBitset,
            ),
        ];
        let mut meter = Meter::new(1000, 16);
        let next = select_next_column(&rows, &slots, &types, EngineMode::SlotBitset, &mut meter).unwrap();
        assert_eq!(next, NextColumn::Split(Slot(1)));
    }

    #[test]
    fn inv3_dependent_index_refutation_and_invertibility_guards() {
        let mut ty = TypeInfo::adt(vec![0, 1]);
        assert!(cycle_refutation_allowed(&ty, 0));
        assert!(!cycle_refutation_allowed(&ty, 1));

        ty.no_confusion = Open::Closed;
        assert!(!cycle_refutation_allowed(&ty, 0));

        ty.no_confusion = Open::Open;
        ty.below = Open::Closed;
        assert!(!cycle_refutation_allowed(&ty, 0));

        ty.below = Open::Open;
        ty.is_mutual = true;
        assert!(!cycle_refutation_allowed(&ty, 0));

        ty.is_mutual = false;
        let mut meter = Meter::new(100, 16);
        let eqs_other = vec![
            IndexEq {
                lhs: Head::Other,
                rhs: Head::Con(ConId(0)),
                lhs_args: vec![],
                rhs_args: vec![],
                binders: 0,
            },
            IndexEq {
                lhs: Head::Con(ConId(0)),
                rhs: Head::Con(ConId(1)),
                lhs_args: vec![],
                rhs_args: vec![],
                binders: 0,
            },
        ];
        assert_eq!(refute_equations(&eqs_other, &ty, &mut meter).unwrap(), Found::Ended);

        // heads::invertible rejects repeated vars, projected paths, path constructors, forced naming free
        assert!(heads_invertible(&ty, &[Head::Var(1), Head::Var(1)], &[], &[]).is_err());
        assert!(heads_invertible(&ty, &[Head::Projected(3)], &[], &[]).is_err());
        assert!(heads_invertible(&ty, &[Head::Var(1)], &[2], &[2]).is_err());
        ty.has_path_constructors = true;
        assert!(heads_invertible(&ty, &[Head::Var(1)], &[], &[]).is_err());
    }

    #[test]
    fn inv4_direct_only_absurd_hit_rotate_and_sticky_stop() {
        let direct_empty = TypeInfo::empty_adt(true);
        let indirect_empty = TypeInfo::empty_adt(false);
        assert_eq!(decide_absurd_split(Slot(0), &direct_empty), AbsurdDecision::SplitAbsurd(Slot(0)));
        assert_eq!(decide_absurd_split(Slot(0), &indirect_empty), AbsurdDecision::StayLeaf);

        let mut eqs = vec![
            CubeEquation { dim: 0, endpoints: (0, 1), satisfied: false },
            CubeEquation { dim: 1, endpoints: (2, 2), satisfied: false },
        ];
        let mut meter = Meter::new(100, 16);
        assert!(resolve_hit_cube_equations(&mut eqs, &mut meter).unwrap());
        assert_eq!(eqs[0].dim, 1);

        let mut hit_ty = TypeInfo::adt(vec![0, 0]);
        hit_ty.has_path_constructors = true;
        assert_eq!(resolve_kept_at(0, &hit_ty), None);

        let mut stop = Stop::Go;
        stop.merge(Stop::Halted(Why::Overlap(0)));
        stop.merge(Stop::Go);
        stop.merge(Stop::FaceCheckOnly);
        assert_eq!(stop, Stop::Halted(Why::Overlap(0)));
    }

    #[test]
    fn inv5_hard_resource_and_depth_limits() {
        let slots = vec![Slot(0)];
        let types = vec![TypeInfo::adt(vec![0, 0])];
        let rows = vec![
            Alive::new(0, false, vec![(Slot(0), Pat::Con { con: ConId(0), args: vec![] }, place(0, 0))], EngineMode::SlotBitset),
            Alive::new(1, false, vec![(Slot(0), Pat::Con { con: ConId(1), args: vec![] }, place(1, 0))], EngineMode::SlotBitset),
        ];
        let out = compile_matrix(rows, slots, types, EngineMode::SlotBitset, 2, 16);
        assert_eq!(out.tree, DecisionTree::Fail(Why::BudgetExceeded));
        assert_eq!(out.stop, Stop::Halted(Why::BudgetExceeded));
    }

    #[test]
    fn abba_candidate_a_and_b_exact_parity_on_64_problems() {
        let corpus = generate_benchmark_corpus();
        assert_eq!(corpus.len(), 64);
        let sum_a = run_corpus_checksum(&corpus, EngineMode::Linear);
        let sum_b = run_corpus_checksum(&corpus, EngineMode::SlotBitset);
        assert_eq!(sum_a, sum_b);

        // Also check single-problem exact tree equality
        for prob in &corpus[..8] {
            let rows_a: Vec<Alive> = prob.clauses.iter().map(|(c, cp, o)| Alive::new(*c, *cp, o.clone(), EngineMode::Linear)).collect();
            let rows_b: Vec<Alive> = prob.clauses.iter().map(|(c, cp, o)| Alive::new(*c, *cp, o.clone(), EngineMode::SlotBitset)).collect();
            let oa = compile_matrix(rows_a, prob.slots.clone(), prob.types.clone(), EngineMode::Linear, 200_000, 64);
            let ob = compile_matrix(rows_b, prob.slots.clone(), prob.types.clone(), EngineMode::SlotBitset, 200_000, 64);
            assert_eq!(outcome_checksum(&oa), outcome_checksum(&ob));
            assert_eq!(oa.tree, ob.tree);
            assert_eq!(oa.covered_slots, ob.covered_slots);
        }
    }
}
