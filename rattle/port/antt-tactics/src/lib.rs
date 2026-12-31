#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

//! Pure-`std` port of `antt-tactics` (`WP-5j`).

pub mod w5j_i01;
pub mod w5j_i02;
pub mod w5j_i03;
pub mod w5j_i04;
pub mod w5j_i05;
pub mod w5j_i06;
pub mod w5j_i07;
pub mod w5j_i08;
pub mod w5j_i09;
pub mod w5j_i10;
pub mod w5j_i11;
pub mod w5j_i12;
pub mod w5j_i13;
pub mod w5j_i14;
pub mod w5j_i15;
pub mod w5j_i16;
pub mod w5j_i17;
pub mod w5j_i18;
pub mod w5j_i19;
pub mod w5j_i20;
pub mod w5j_i21;
pub mod w5j_i22;
pub mod w5j_i23;
pub mod w5j_i24;
pub mod w5j_i25;
pub mod w5j_i26;
pub mod w5j_i27;
pub mod w5j_i28;
pub mod w5j_i29;
pub mod w5j_i30;
pub mod w5j_i31;
pub mod w5j_i32;
pub mod w5j_i33;
pub mod w5j_i34;
pub mod w5j_i35;
pub mod w5j_i36;
pub mod w5j_i37;
pub mod w5j_i38;
pub mod w5j_i39;
pub mod w5j_i40;
pub mod w5j_i41;
pub mod w5j_i42;
pub mod w5j_i43;
pub mod w5j_i44;
pub mod w5j_i45;
pub mod w5j_i46;
pub mod w5j_i47;
pub mod w5j_i48;
pub mod w5j_i49;
pub mod w5j_i50;
pub mod w5j_i51;
pub mod w5j_i52;
pub mod w5j_i53;
pub mod w5j_i54;
pub mod w5j_i55;
pub mod w5j_i56;
pub mod w5j_i57;
pub mod w5j_i58;
pub mod w5j_i59;
pub mod w5j_i60;

#[cfg(test)]
mod tests {
    use super::w5j_i01::{CcClassesB, CcNode, TacticError};
    use super::w5j_i02::{check_what_is_made, shift_proof, BinderEntry, ProofTerm, TacticState};

    #[test]
    fn inv1_type_stratified_cc_signatures() {
        let nodes = vec![
            CcNode { form: 0, which: 0, tells: true, of: None, parts: [0, 0] },
            CcNode { form: 0, which: 1, tells: true, of: None, parts: [1, 1] },
            CcNode { form: 1, which: 7, tells: false, of: Some(0), parts: [0, 0] },
            CcNode { form: 1, which: 7, tells: false, of: Some(1), parts: [0, 0] },
            CcNode { form: 1, which: 7, tells: false, of: None, parts: [0, 0] },
            CcNode { form: 1, which: 7, tells: false, of: None, parts: [0, 0] },
        ];
        let mut b = CcClassesB::new(nodes.len());
        b.close(&nodes, &[], 10_000).unwrap();
        assert!(!b.same(2, 3));
        assert!(!b.same(4, 5));
        assert_eq!(b.untyped, vec![(4, 5)]);
    }

    #[test]
    fn inv2_in_loop_fuel_metering() {
        let nodes: Vec<CcNode> = (0..64)
            .map(|i| CcNode { form: 1, which: i, tells: true, of: None, parts: [i, i] })
            .collect();
        let mut b = CcClassesB::new(nodes.len());
        assert_eq!(b.close(&nodes, &[(0, 1), (1, 2)], 10), Err(TacticError::BoundMet));
        assert!(b.work <= 11);
    }

    #[test]
    fn inv3_complete_branch_rollback() {
        let mut st = TacticState::default();
        st.cx_depth = 2;
        st.reach.push(1);
        let snap = st.clone();
        let m = st.begin_branch();
        st.cx_depth = 5;
        st.reach.push(9);
        st.entered = 3;
        st.hypotheses.push(4);
        st.trail.push(8);
        st.rollback_branch(m);
        assert_eq!(st, snap);
    }

    #[test]
    fn inv4_hypothesis_and_blank_scope_isolation() {
        let st = TacticState {
            open_blanks: 2,
            entries: vec![
                BinderEntry { level: 0, ty: Some(10) },
                BinderEntry { level: 1, ty: None },
            ],
            ..TacticState::default()
        };
        assert_eq!(st.visible_hypotheses(), vec![0]);
        assert_eq!(st.check_typed_var(0), Ok(10));
        assert_eq!(st.check_typed_var(1), Err(TacticError::TypeMismatch));
        assert_eq!(st.check_closed_target(&[0, 1]), Ok(()));
        assert_eq!(st.check_closed_target(&[0, 2]), Err(TacticError::OpenBlankInTarget));
    }

    #[test]
    fn inv5_debruijn_shift_and_kernel_check() {
        let term = ProofTerm::Lam(Box::new(ProofTerm::App(
            Box::new(ProofTerm::Var(0)),
            Box::new(ProofTerm::Var(1)),
        )));
        let shifted = shift_proof(&term, 2, 0);
        assert_eq!(
            shifted,
            ProofTerm::Lam(Box::new(ProofTerm::App(
                Box::new(ProofTerm::Var(0)),
                Box::new(ProofTerm::Var(3)),
            )))
        );
        assert_eq!(check_what_is_made(true, true), Err(TacticError::IllTypedProof));
        assert_eq!(check_what_is_made(false, false), Err(TacticError::IllTypedProof));
        assert_eq!(check_what_is_made(true, false), Ok(()));
    }
}
