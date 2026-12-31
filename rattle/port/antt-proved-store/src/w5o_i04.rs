//! W5o-I04: Unit tests — BVAR/FVAR/BINDERS/CLO/WCLO/marks/listed-64 boundary invariants.

#[cfg(test)]
mod tests {
    use crate::w5o_i02::{Heap, BINDERS, BVAR, CLO, FVAR, NAT, PARAM, WCLO};
    use crate::w5o_i06::StoreError;

    #[test]
    fn unit_bvar_fvar_and_binders_exact() {
        let (mut h, _m) = Heap::new(true, 1 << 20);
        let b0 = h.mk(BVAR, 0, &[]).expect("b0");
        let b64 = h.mk(BVAR, 64, &[]).expect("b64");
        assert!(!b0.closed());
        assert_eq!(h.loose(b0), 1);
        assert_eq!(h.mask(b0), 1);
        assert_eq!(h.loose(b64), 65);
        assert_eq!(h.mask(b64), 0);
        assert_eq!(h.mk(BVAR, 0xFFFF_FFFF, &[]).unwrap_err(), StoreError::InvalidBvarAux { aux: 0xFFFF_FFFF });
        assert_eq!(h.mk(BVAR, 0, &[b0]).unwrap_err(), StoreError::InvalidBvarKids { len: 1 });

        // FVAR is never inlined and sets top = aux + 1
        let fv = h.mk(FVAR, 9, &[]).expect("fv");
        assert!(fv.is_node());
        assert_eq!(h.top(fv), 10);

        // Binder tag 96 binds kid >= 1: BVAR(64) under binder becomes 63 -> bit 63 set!
        let bound_64 = h.mk(BINDERS, 0, &[fv, b64]).expect("bind 64");
        assert_eq!(h.mask(bound_64), 1u64 << 63);
        assert_eq!(h.loose(bound_64), 64);

        // Binder closing sole BVAR(0) demotes to closed node!
        let closed_lam = h.mk(BINDERS, 0, &[fv, b0]).expect("closed lam");
        assert!(closed_lam.closed());
        assert_eq!(h.loose(closed_lam), 0);

        // CLO / WCLO: exclude kids[0] OPEN flag, preserve PARAMS & top, weight == 1
        let p = h.mk(PARAM, 1, &[]).expect("param");
        let open_with_param = h.mk(20, 0, &[b0, p, fv]).expect("open");
        let clo = h.mk(CLO, 0, &[open_with_param]).expect("clo");
        let wclo = h.mk(WCLO, 0, &[open_with_param]).expect("wclo");
        assert!(clo.closed());
        assert!(clo.has_params());
        assert_eq!(h.top(clo), 10);
        assert_eq!(h.weight(clo), 1);
        assert_eq!(h.weight(wclo), 1);

        // First-writer-wins marks dedup
        let n1 = h.mk_marked(0b001, NAT, 42, &[fv]).expect("n1");
        let n2 = h.mk_marked(0b110, NAT, 42, &[fv]).expect("n2");
        assert_eq!(n1, n2);
        assert_eq!(n1.marks(), 0b001);
    }
}
