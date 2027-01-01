#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

pub mod w4_i01;
pub mod w4_i02;
pub mod w4_i03;
pub mod w4_i04;
pub mod w4_i05;
pub mod w4_i06;
pub mod w4_i07;
pub mod w4_i08;
pub mod w4_i09;
pub mod w4_i10;
pub mod w4_i11;
pub mod w4_i12;
pub mod w4_i13;
pub mod w4_i14;
pub mod w4_i15;
pub mod w4_i16;
pub mod w4_i17;
pub mod w4_i18;
pub mod w4_i19;
pub mod w4_i20;
pub mod w4_i21;
pub mod w4_i22;
pub mod w4_i23;
pub mod w4_i24;
pub mod w4_i25;
pub mod w4_i26;
pub mod w4_i27;
pub mod w4_i28;
pub mod w4_i29;
pub mod w4_i30;
pub mod w4_i31;
pub mod w4_i32;
pub mod w4_i33;
pub mod w4_i34;
pub mod w4_i35;
pub mod w4_i36;
pub mod w4_i37;
pub mod w4_i38;
pub mod w4_i39;
pub mod w4_i40;
pub mod w4_i41;
pub mod w4_i42;
pub mod w4_i43;
pub mod w4_i44;
pub mod w4_i45;
pub mod w4_i46;
pub mod w4_i47;
pub mod w4_i48;
pub mod w4_i49;
pub mod w4_i50;
pub mod w4_i51;
pub mod w4_i52;
pub mod w4_i53;
pub mod w4_i54;
pub mod w4_i55;
pub mod w4_i56;
pub mod w4_i57;
pub mod w4_i58;
pub mod w4_i59;
pub mod w4_i60;

#[cfg(test)]
mod wave_v2_tests {
    use crate::w4_i01::{Ix, TermsMode};
    use crate::w4_i03::{Fields, Terms, Tm};

    #[test]
    fn nested_rec_shift_preserves_outer_field_offset() {
        let mut terms = Terms::new(TermsMode::FastIntern);
        let v0 = terms.add(Tm::Var(Ix(0))).expect("v0");
        terms.field_items.push(v0);
        let inner = terms.add(Tm::Rec(Fields { start: 0, len: 1 })).expect("inner");
        terms.field_items.push(inner);
        let outer = terms.add(Tm::Rec(Fields { start: 1, len: 1 })).expect("outer");

        let shifted_outer = terms.shift(outer, 0, 1).expect("shift outer");
        let Tm::Rec(outer_f) = terms.get(shifted_outer).expect("outer node") else {
            panic!("expected Rec");
        };
        assert_eq!(outer_f.len, 1);
        let shifted_inner = terms.field_items[outer_f.start as usize];
        let Tm::Rec(inner_f) = terms.get(shifted_inner).expect("inner node") else {
            panic!("outer field pointed to non-Rec node (stale offset)");
        };
        assert_eq!(inner_f.len, 1);
        let shifted_v0 = terms.field_items[inner_f.start as usize];
        assert_eq!(terms.get(shifted_v0), Some(Tm::Var(Ix(1))));
    }
}
