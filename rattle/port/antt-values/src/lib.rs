#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

pub mod w5m_i01;
pub mod w5m_i02;
pub mod w5m_i03;
pub mod w5m_i04;
pub mod w5m_i05;
pub mod w5m_i06;
pub mod w5m_i07;
pub mod w5m_i08;
pub mod w5m_i09;
pub mod w5m_i10;
pub mod w5m_i11;
pub mod w5m_i12;
pub mod w5m_i13;
pub mod w5m_i14;
pub mod w5m_i15;
pub mod w5m_i16;
pub mod w5m_i17;
pub mod w5m_i18;
pub mod w5m_i19;
pub mod w5m_i20;
pub mod w5m_i21;
pub mod w5m_i22;
pub mod w5m_i23;
pub mod w5m_i24;
pub mod w5m_i25;
pub mod w5m_i26;
pub mod w5m_i27;
pub mod w5m_i28;
pub mod w5m_i29;
pub mod w5m_i30;
pub mod w5m_i31;
pub mod w5m_i32;
pub mod w5m_i33;
pub mod w5m_i34;
pub mod w5m_i35;
pub mod w5m_i36;
pub mod w5m_i37;
pub mod w5m_i38;
pub mod w5m_i39;
pub mod w5m_i40;
pub mod w5m_i41;
pub mod w5m_i42;
pub mod w5m_i43;
pub mod w5m_i44;
pub mod w5m_i45;
pub mod w5m_i46;
pub mod w5m_i47;
pub mod w5m_i48;
pub mod w5m_i49;
pub mod w5m_i50;
pub mod w5m_i51;
pub mod w5m_i52;
pub mod w5m_i53;
pub mod w5m_i54;
pub mod w5m_i55;
pub mod w5m_i56;
pub mod w5m_i57;
pub mod w5m_i58;
pub mod w5m_i59;
pub mod w5m_i60;

#[cfg(test)]
mod wave_v2_tests {
    use crate::w5m_i01::{EvalMode, Meter};
    use crate::w5m_i02::{DimTarget, Subst, ValArena};
    use crate::w5m_i04::{subst_restrict, Tm};

    #[test]
    fn subst_restrict_avoids_variable_capture_under_lam() {
        let tm = Tm::lam(1, Tm::Atom(0));
        let subst = Subst::new(vec![(0, DimTarget::Atom(1))]);
        let mut meter = Meter::new(1000, 64);
        let out = subst_restrict(&tm, &subst, EvalMode::SkipMemoMask, &mut meter).expect("subst");
        let Tm::Lam { binder, body, .. } = out else {
            panic!("expected Lam");
        };
        assert_ne!(binder, 1, "binder must be alpha-renamed to avoid capturing Atom(1)");
        assert_eq!(*body, Tm::Atom(1));
    }

    #[test]
    fn val_arena_push_words_rejects_full_without_overflow() {
        let mut arena = ValArena::new(4);
        assert_eq!(arena.push_words(&[1, 2, 3]), Ok(0));
        assert!(arena.push_words(&[4, 5]).is_err());
    }
}
