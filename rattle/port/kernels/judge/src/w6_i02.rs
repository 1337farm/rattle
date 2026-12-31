//! W6-I02: Mandatory negative/rejection soundness tests (`Type:Type`, level overflow, `MAX_WRITTEN`,
//! `under()` rollback, 65+ nested binders, duplicate `RecTy` labels, `UnitsEntry` separation, gas limit).

#[cfg(test)]
mod tests {
    use crate::w6_i03::{Context, TypeChecker};
    use crate::w6_i12::Val;
    use crate::w6_i15::{TermArena, TermNode};
    use crate::w6_i18::{LevelArena, MAX_WRITTEN};
    use crate::w6_i20::{JudgeStop, Limit, Meter, No};

    #[test]
    fn negative_type_in_type_rejected() {
        let mut arena = TermArena::new(1);
        let mut levels = LevelArena::new();
        let mut tc = TypeChecker::new(false);
        let mut cx = Context::new();
        let mut meter = Meter::new(1000, 64);

        let l0 = levels.nat(0).expect("l0");
        let type0 = arena.intern(TermNode::Type(l0)).expect("t0");
        let err = tc.check(&arena, &mut levels, &mut cx, type0, &Val::Type(l0), &mut meter).unwrap_err();
        assert_eq!(err, JudgeStop::Refusal(No::TypeMismatch));
    }

    #[test]
    fn negative_level_overflow_and_max_written_rejected() {
        let mut arena = TermArena::new(2);
        let mut levels = LevelArena::new();
        let mut tc = TypeChecker::new(false);
        let mut cx = Context::new();
        let mut meter = Meter::new(1000, 64);

        let lmax = levels.param(0, u64::MAX).expect("lmax");
        assert_eq!(levels.succ(lmax).unwrap_err(), JudgeStop::Limit(Limit::Ids));

        let too_big = levels.nat(MAX_WRITTEN + 1).expect("big");
        let tbig = arena.intern(TermNode::Type(too_big)).expect("tbig");
        assert_eq!(
            tc.infer(&arena, &mut levels, &mut cx, tbig, &mut meter).unwrap_err(),
            JudgeStop::Refusal(No::LevelTooLarge)
        );
    }

    #[test]
    fn negative_under_face_rollback_on_err_and_duplicate_rec_labels() {
        let mut arena = TermArena::new(3);
        let mut levels = LevelArena::new();
        let mut tc = TypeChecker::new(false);
        let mut cx = Context::new();
        let mut meter = Meter::new(1000, 64);

        cx.push(Val::NatTy);
        let orig = cx.env[0].clone();
        let _ = cx.under_face(77, 0, Val::NatLit(999), |_| -> Result<(), JudgeStop> {
            Err(JudgeStop::Refusal(No::BoundaryMismatch))
        });
        assert_eq!(cx.face_tag, 0);
        assert_eq!(cx.env[0], orig);

        let nat = arena.intern(TermNode::NatTy).expect("n");
        let dup_rec = arena
            .intern(TermNode::RecTy(vec![
                ("x".to_string(), nat),
                ("x".to_string(), nat),
            ]))
            .expect("rec");
        assert_eq!(
            tc.infer(&arena, &mut levels, &mut cx, dup_rec, &mut meter).unwrap_err(),
            JudgeStop::Refusal(No::InvalidRecordType)
        );
    }

    #[test]
    fn negative_units_entry_no_aliasing_and_65_binders_live() {
        let mut arena = TermArena::new(4);
        let mut tc = TypeChecker::new(false);
        let mut meter = Meter::new(10_000, 256);

        tc.conv.record_cheaply(Val::NatTy, 1);
        assert!(!tc.conv.has_one_element(&Val::NatTy));
        let eq = tc
            .conv
            .equal(&arena, &mut tc.eval, 0, 0, Some(&Val::NatTy), &Val::NatLit(1), &Val::NatLit(2), &mut meter)
            .expect("conv");
        assert!(!eq);

        let v69 = arena.intern(TermNode::Var(69)).expect("v69");
        assert!(arena.mentions_var(v69, 69));
        let mut body = v69;
        let nat_lit = arena.intern(TermNode::NatLit(42)).expect("42");
        for _ in 0..70 {
            body = arena.intern(TermNode::Let(nat_lit, body)).expect("let");
        }
        let val = tc.eval.eval(&arena, &[], body, &mut meter).expect("eval");
        assert_eq!(val, Val::NatLit(42));
    }

    #[test]
    fn negative_gas_limit_enforced() {
        let mut meter = Meter::new(1, 16);
        let mut hit_limit = false;
        for _ in 0..20 {
            if meter.tick(1) == Err(JudgeStop::Limit(Limit::Steps)) {
                hit_limit = true;
                break;
            }
        }
        assert!(hit_limit);
    }
}
