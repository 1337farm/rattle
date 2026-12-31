#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

//! Pure-`std` port of `antt-refiner` (`WP-5i`).

pub mod w5i_i01;
pub mod w5i_i02;
pub mod w5i_i03;
pub mod w5i_i04;
pub mod w5i_i05;
pub mod w5i_i06;
pub mod w5i_i07;
pub mod w5i_i08;
pub mod w5i_i09;
pub mod w5i_i10;
pub mod w5i_i11;
pub mod w5i_i12;
pub mod w5i_i13;
pub mod w5i_i14;
pub mod w5i_i15;
pub mod w5i_i16;
pub mod w5i_i17;
pub mod w5i_i18;
pub mod w5i_i19;
pub mod w5i_i20;
pub mod w5i_i21;
pub mod w5i_i22;
pub mod w5i_i23;
pub mod w5i_i24;
pub mod w5i_i25;
pub mod w5i_i26;
pub mod w5i_i27;
pub mod w5i_i28;
pub mod w5i_i29;
pub mod w5i_i30;
pub mod w5i_i31;
pub mod w5i_i32;
pub mod w5i_i33;
pub mod w5i_i34;
pub mod w5i_i35;
pub mod w5i_i36;
pub mod w5i_i37;
pub mod w5i_i38;
pub mod w5i_i39;
pub mod w5i_i40;
pub mod w5i_i41;
pub mod w5i_i42;
pub mod w5i_i43;
pub mod w5i_i44;
pub mod w5i_i45;
pub mod w5i_i46;
pub mod w5i_i47;
pub mod w5i_i48;
pub mod w5i_i49;
pub mod w5i_i50;
pub mod w5i_i51;
pub mod w5i_i52;
pub mod w5i_i53;
pub mod w5i_i54;
pub mod w5i_i55;
pub mod w5i_i56;
pub mod w5i_i57;
pub mod w5i_i58;
pub mod w5i_i59;
pub mod w5i_i60;

#[cfg(test)]
mod tests {
    use super::w5i_i01::{MetaStore, SolveError, Term};
    use super::w5i_i02::{
        audit_comparison, check_admission, solve_levels, AuditVerdict, Job, KernelAnswer,
        LevelEq, LevelError, RefinerState, Stage,
    };
    use super::w5i_i03::{refine_batch_a, refine_batch_b, Fnv1aBuildHasher};
    use std::collections::HashMap;

    #[test]
    fn inv1_acyclic_metas_guards_and_faces() {
        let mut ms = MetaStore::default();
        ms.scope_depth.insert(1, 2);
        // Direct cycle
        assert_eq!(
            ms.solve(1, &[], Term::App(Box::new(Term::Var(0)), Box::new(Term::Meta(1)))),
            Err(SolveError::Occurs(1))
        );
        // Indirect via guard
        ms.guard_waits.insert(9, vec![1]);
        assert_eq!(
            ms.solve(1, &[], Term::Guard(9, Box::new(Term::Var(0)))),
            Err(SolveError::TermWaits(1))
        );
        // Cubical face mention
        ms.face_mentions.insert(2, vec![1]);
        assert_eq!(ms.solve(1, &[], Term::Meta(2)), Err(SolveError::Occurs(1)));
        assert!(!ms.solutions.contains_key(&1));
    }

    #[test]
    fn inv2_scope_safety_and_repeated_spine_vars() {
        let mut ms = MetaStore::default();
        ms.scope_depth.insert(3, 1);
        // Repeated var 5 in spine must be dropped, so referencing Var(5) fails OutOfScope
        assert_eq!(
            ms.solve(3, &[5, 5, 6], Term::Var(5)),
            Err(SolveError::OutOfScope(5))
        );
        // Unique var 6 in spine succeeds
        assert_eq!(ms.solve(3, &[5, 5, 6], Term::Var(6)), Ok(()));
    }

    #[test]
    fn inv3_complete_trial_rollback() {
        let mut st = RefinerState::default();
        st.blanks.push(1);
        st.record_met(10, 20);
        let snap = st.clone();
        let mark = st.begin_trial();

        st.blanks.push(2);
        st.levels.push(3);
        st.jobs.push(Job { job_id: 1, posted: 1, stage: Stage::Horizon, lhs: 1, rhs: 2 });
        st.woken.push(9);
        st.woken_terms.push(8);
        st.failed.push(7);
        st.told.push(6);
        st.left_apart.push((4, 5));
        st.record_met(30, 40);

        st.drop_trial(mark);
        assert_eq!(st, snap);
    }

    #[test]
    fn inv4_deterministic_scheduling_and_order_independent_levels() {
        let mut st = RefinerState::default();
        st.jobs.push(Job { job_id: 9, posted: 2, stage: Stage::One, lhs: 1, rhs: 2 });
        st.jobs.push(Job { job_id: 2, posted: 1, stage: Stage::Horizon, lhs: 1, rhs: 2 });
        st.jobs.push(Job { job_id: 1, posted: 1, stage: Stage::Horizon, lhs: 1, rhs: 2 });
        let ordered = st.jobs_under(Stage::One);
        assert_eq!(ordered.iter().map(|j| j.job_id).collect::<Vec<_>>(), vec![1, 2, 9]);

        let eqs1 = vec![
            LevelEq { lhs: 2, rhs: 3, delta: 1 },
            LevelEq { lhs: 3, rhs: 4, delta: 2 },
        ];
        let eqs2 = vec![eqs1[1], eqs1[0]];
        assert_eq!(solve_levels(eqs1, 1), solve_levels(eqs2, 1));
        assert_eq!(
            solve_levels(vec![LevelEq { lhs: 2, rhs: 2, delta: 1 }], 0),
            Err(LevelError::Unsatisfiable)
        );
        assert_eq!(
            solve_levels(vec![LevelEq { lhs: 0, rhs: 1, delta: 0 }], 2),
            Err(LevelError::FrozenBlank(0))
        );
    }

    #[test]
    fn inv5_fail_closed_audit_and_left_apart_refusal() {
        assert_eq!(audit_comparison(true, true, KernelAnswer::Yes), AuditVerdict::Ok(None));
        assert_eq!(audit_comparison(false, false, KernelAnswer::Yes), AuditVerdict::FailTheAudit);
        assert_eq!(audit_comparison(true, false, KernelAnswer::Differ), AuditVerdict::FailTheAudit);
        assert_eq!(audit_comparison(true, false, KernelAnswer::NoHard), AuditVerdict::FailTheAudit);
        assert_eq!(check_admission(true, false, &[(1, 2)]), AuditVerdict::RefuseLeftApart);
        assert_eq!(check_admission(true, false, &[]), AuditVerdict::Ok(Some(true)));
    }

    #[test]
    fn abba_parity_refiner_batch() {
        let jobs = vec![
            Job { job_id: 3, posted: 2, stage: Stage::One, lhs: 11, rhs: 22 },
            Job { job_id: 1, posted: 1, stage: Stage::Walk, lhs: 33, rhs: 44 },
            Job { job_id: 2, posted: 1, stage: Stage::Horizon, lhs: 55, rhs: 66 },
        ];
        let a = refine_batch_a(&jobs);
        let mut scratch = Vec::new();
        let mut seen: HashMap<u32, u64, Fnv1aBuildHasher> = HashMap::with_hasher(Fnv1aBuildHasher);
        let b = refine_batch_b(&jobs, &mut scratch, &mut seen);
        assert_eq!(a, b);
    }
}
