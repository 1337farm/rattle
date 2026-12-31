#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

//! Pure-`std` port of `antt-text` (`WP-5e`).

pub mod w5e_i01;
pub mod w5e_i02;
pub mod w5e_i03;
pub mod w5e_i04;
pub mod w5e_i05;
pub mod w5e_i06;
pub mod w5e_i07;
pub mod w5e_i08;
pub mod w5e_i09;
pub mod w5e_i10;
pub mod w5e_i11;
pub mod w5e_i12;
pub mod w5e_i13;
pub mod w5e_i14;
pub mod w5e_i15;
pub mod w5e_i16;
pub mod w5e_i17;
pub mod w5e_i18;
pub mod w5e_i19;
pub mod w5e_i20;
pub mod w5e_i21;
pub mod w5e_i22;
pub mod w5e_i23;
pub mod w5e_i24;
pub mod w5e_i25;
pub mod w5e_i26;
pub mod w5e_i27;
pub mod w5e_i28;
pub mod w5e_i29;
pub mod w5e_i30;
pub mod w5e_i31;
pub mod w5e_i32;
pub mod w5e_i33;
pub mod w5e_i34;
pub mod w5e_i35;
pub mod w5e_i36;
pub mod w5e_i37;
pub mod w5e_i38;
pub mod w5e_i39;
pub mod w5e_i40;
pub mod w5e_i41;
pub mod w5e_i42;
pub mod w5e_i43;
pub mod w5e_i44;
pub mod w5e_i45;
pub mod w5e_i46;
pub mod w5e_i47;
pub mod w5e_i48;
pub mod w5e_i49;
pub mod w5e_i50;
pub mod w5e_i51;
pub mod w5e_i52;
pub mod w5e_i53;
pub mod w5e_i54;
pub mod w5e_i55;
pub mod w5e_i56;
pub mod w5e_i57;
pub mod w5e_i58;
pub mod w5e_i59;
pub mod w5e_i60;

#[cfg(test)]
mod tests {
    use super::w5e_i01::{check_wire_depth, is_projection_dot, FrontError, LineMap, StackBudget};
    use super::w5e_i02::{
        decode_door_list, decode_varint_canonical, quote_read, quote_write, resolve_back_ref,
        LocalsA, LocalsB,
    };

    #[test]
    fn inv1_utf8_linemap_and_projection_dot() {
        let src = "αβγ\n… .f\n\u{00c5}.g";
        let lm = LineMap::new(src);
        for off in 0..=src.len() + 8 {
            let (line, col) = lm.line_col(src, off);
            assert!(line >= 1 && line <= lm.line_starts.len());
            assert!(col >= 1);
            let _ = lm.offset_of(src, line, col);
        }
        let dot_pos = src.rfind('.').unwrap();
        assert!(is_projection_dot(src, dot_pos));
    }

    #[test]
    fn inv2_bounded_stack_and_wire_depth() {
        let mut b = StackBudget::new(2, 10);
        assert!(b.enter().is_ok());
        assert!(b.enter().is_ok());
        assert_eq!(b.enter(), Err(FrontError::ResourceLimit));
        b.leave();
        assert!(check_wire_depth(47).is_ok());
        assert_eq!(check_wire_depth(48), Err(FrontError::WireDepthLimit));
    }

    #[test]
    fn inv3_debruijn_shadowing_and_locals_parity() {
        let mut a = LocalsA::default();
        let mut b = LocalsB::default();
        for name in ["x", "_", "y", "x", "_"] {
            a.push(name);
            b.push(name);
        }
        assert_eq!(a.index_of("x", 0), Ok(1));
        assert_eq!(b.index_of("x", 0), Ok(1));
        assert_eq!(a.index_of("x", 1), Ok(4));
        assert_eq!(b.index_of("x", 1), Ok(4));
        assert_eq!(a.index_of("x", 3), Err(1));
        assert_eq!(b.index_of("x", 3), Err(1));
        for _ in 0..5 {
            a.pop();
            b.pop();
        }
        assert!(a.index.is_empty());
        assert!(b.head.is_empty());
    }

    #[test]
    fn inv4_canonical_quoting_roundtrip() {
        for s in ["", "--", "{-", "\\", "\"\"", "\u{200b}abc\n"] {
            let q = quote_write(s);
            assert_eq!(quote_read(&q).unwrap(), s);
        }
        assert_eq!(quote_write("\""), "\"\\u{22}\"");
        assert_eq!(quote_read("\"\\u{0041}\""), Err(FrontError::InvalidEscape));
        assert_eq!(quote_read("\"\\u{A}\""), Err(FrontError::InvalidEscape));
        assert_eq!(quote_read("\"\\u{41}\""), Err(FrontError::InvalidEscape));
    }

    #[test]
    fn inv5_canonical_varints_and_bounds_checked_door() {
        assert_eq!(decode_varint_canonical(&[0x80, 0x00]), Err(FrontError::NonCanonicalVarint));
        assert_eq!(
            decode_varint_canonical(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02]),
            Err(FrontError::NonCanonicalVarint)
        );
        assert_eq!(decode_door_list(&[2, 5, 6]), Ok(vec![5, 6]));
        assert_eq!(decode_door_list(&[2, 5, 6, 99]), Err(FrontError::TrailingBytes));
        assert_eq!(decode_door_list(&[0xff, 0x7f, 1]), Err(FrontError::TruncatedFrame));
        assert_eq!(resolve_back_ref(&[10, 20, 30], 2, 1), Ok(20));
        assert_eq!(resolve_back_ref(&[10, 20], 1, 5), Err(FrontError::InvalidBackRef));
    }
}
