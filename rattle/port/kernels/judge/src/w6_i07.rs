//! W6-I07: Positive conversion, η-equivalence, Empty-type equality, and level polymorphism tests.

#[cfg(test)]
mod tests {
    use crate::w6_i03::Context;
    use crate::w6_i11::Kernel;
    use crate::w6_i12::Val;
    use crate::w6_i15::{TermArena, TermNode};
    use crate::w6_i18::LevelArena;
    use crate::w6_i20::Meter;

    #[test]
    fn positive_eta_empty_and_level_polymorphism() {
        let mut arena = TermArena::new(42);
        let mut levels = LevelArena::new();
        let mut cx = Context::new();
        let mut meter = Meter::new(10_000, 128);

        // Level polymorphism: max(α, α+1) == α+1
        let a0 = levels.param(0, 0).expect("a0");
        let a1 = levels.succ(a0).expect("a1");
        assert_eq!(levels.max(a0, a1).expect("max"), a1);
        assert!(levels.fits_in(a0, a1).expect("fits"));

        // Empty type: any two neutral variables x, y : Empty are definitionally equal
        let k = Kernel::open(42, false);
        let mut door = k.connect();
        cx.push(Val::EmptyTy);
        cx.push(Val::EmptyTy);
        let x = arena.intern(TermNode::Var(0)).expect("x");
        let y = arena.intern(TermNode::Var(1)).expect("y");
        let rec = door
            .judge_equal(&arena, &mut levels, &cx, Some(&Val::EmptyTy), x, y, &mut meter)
            .expect("empty eq");
        assert!(rec.accepted);
        assert_eq!(rec.audit_leaks_detected, 0);

        // η-equivalence: λx. f x  ≡  f
        let f_var = arena.intern(TermNode::Var(0)).expect("f");
        let x_var = arena.intern(TermNode::Var(0)).expect("x");
        let f_shifted = arena.intern(TermNode::Var(1)).expect("f_s");
        let app = arena.intern(TermNode::App(f_shifted, x_var)).expect("app");
        let eta_lam = arena.intern(TermNode::Lam(app)).expect("eta");
        let mut cx2 = Context::new();
        let nat_ty = arena.intern(TermNode::NatTy).expect("nat");
        cx2.push(Val::Pi(Box::new(Val::NatTy), Vec::new(), nat_ty));
        let rec_eta = door
            .judge_equal(&arena, &mut levels, &cx2, Some(&cx2.types[0]), eta_lam, f_var, &mut meter)
            .expect("eta eq");
        assert!(rec_eta.accepted);
    }
}
