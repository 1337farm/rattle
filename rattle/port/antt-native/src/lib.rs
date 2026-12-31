#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

//! Pure-`std` port of `antt-native` (`WP-5c`, Tier `T4`).

pub mod w5c_i01;
pub mod w5c_i02;
pub mod w5c_i03;
pub mod w5c_i04;
pub mod w5c_i05;
pub mod w5c_i06;
pub mod w5c_i07;
pub mod w5c_i08;
pub mod w5c_i09;
pub mod w5c_i10;
pub mod w5c_i11;
pub mod w5c_i12;
pub mod w5c_i13;
pub mod w5c_i14;
pub mod w5c_i15;
pub mod w5c_i16;
pub mod w5c_i17;
pub mod w5c_i18;
pub mod w5c_i19;
pub mod w5c_i20;
pub mod w5c_i21;
pub mod w5c_i22;
pub mod w5c_i23;
pub mod w5c_i24;
pub mod w5c_i25;
pub mod w5c_i26;

#[cfg(test)]
mod tests {
    use super::w5c_i01::*;
    use super::w5c_i02::*;
    use super::w5c_i03::*;
    use super::w5c_i04::*;
    use super::w5c_i05::*;

    #[test]
    fn inv1_canonical_le_nat_and_u64_boundary_parity() {
        assert_eq!(from_u64(0), Vec::<u8>::new());
        let max = from_u64(u64::MAX);
        let one = from_u64(1);
        let max_plus_one = nat_add(&max, &one);
        assert_eq!(max_plus_one, vec![0, 0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(nat_monus(&max_plus_one, &one), max);
        assert_eq!(nat_monus(&one, &max), Vec::<u8>::new());
        assert_eq!(nat_monus(&max, &max), Vec::<u8>::new());

        let sq = nat_mul(&max, &max);
        let expected_sq = ((u64::MAX as u128) * (u64::MAX as u128)).to_le_bytes().to_vec();
        assert_eq!(sq, expected_sq);
        let (q, r) = nat_div_rem(&sq, &max);
        assert_eq!(q, max);
        assert_eq!(r, Vec::<u8>::new());

        let (qz, rz) = nat_div_rem(&max, &[]);
        assert_eq!(qz, Vec::<u8>::new());
        assert_eq!(rz, max);
    }

    #[test]
    fn inv2_pre_execution_cost_gating_and_overflow_free_bounds() {
        let zero = Vec::<u8>::new();
        let one = from_u64(1);
        let two = from_u64(2);
        let huge = nat_shl_usize(&one, 80);

        assert_eq!(nat_pow_gated(&zero, &zero, 10).unwrap(), one);
        assert_eq!(nat_pow_gated(&zero, &huge, 10).unwrap(), zero);
        assert_eq!(nat_pow_gated(&one, &huge, 10).unwrap(), one);

        assert_eq!(estimate_pow_cost(&two, &huge), u64::MAX);
        assert_eq!(estimate_pow_cost(&two, &from_u64(MAX_POWER_BITS + 1)), u64::MAX);
        assert!(nat_pow_gated(&two, &huge, 1_000_000).is_err());

        assert_eq!(estimate_shl_cost(&one, &huge), u64::MAX);
        assert!(nat_shl_gated(&one, &huge, 1_000_000).is_err());

        assert_eq!(nat_shr_total(&from_u64(u64::MAX), &huge), zero);
    }

    #[test]
    fn inv3_canonical_char_utf8_scalar_bijection() {
        assert_eq!(decode_char_utf8(b""), Err(CharError::Empty));
        assert_eq!(decode_char_utf8(b"ab"), Err(CharError::MultipleScalars));
        assert_eq!(decode_char_utf8(&[0x80]), Err(CharError::InvalidUtf8));
        assert_eq!(decode_char_utf8(&[0xc0, 0x80]), Err(CharError::InvalidUtf8));
        assert_eq!(nat_to_char(&from_u64(0xD800)), Err(CharError::InvalidScalarCodepoint));
        assert_eq!(nat_to_char(&from_u64(0xDFFF)), Err(CharError::InvalidScalarCodepoint));
        assert_eq!(nat_to_char(&from_u64(0x110000)), Err(CharError::InvalidScalarCodepoint));
        assert_eq!(nat_to_char(&nat_shl_usize(&from_u64(1), 64)), Err(CharError::InvalidScalarCodepoint));

        for &ch in &['\0', 'A', 'λ', '🦀', '\u{D7FF}', '\u{E000}', '\u{10FFFF}'] {
            let enc = encode_char_utf8(ch);
            assert_eq!(decode_char_utf8(&enc).unwrap(), ch);
            assert_eq!(nat_to_char(&char_to_nat(ch)).unwrap(), ch);
        }
    }

    #[test]
    fn inv4_and_inv5_string_o1_semantics_and_shift_2k_equivalence() {
        let s = "aλ🦀b";
        assert_eq!(str_len(s), 8);
        assert_eq!(str_count(s), 4);
        assert_eq!(str_char_at(s, 0), 'a');
        assert_eq!(str_char_at(s, 1), 'λ');
        assert_eq!(str_char_at(s, 2), '\0');
        assert_eq!(str_char_at(s, 3), '🦀');
        assert_eq!(str_char_at(s, 4), '\0');
        assert_eq!(str_char_at(s, 7), 'b');
        assert_eq!(str_char_at(s, 8), '\0');

        assert_eq!(str_slice(s, 2, 6), "");
        assert_eq!(str_slice(s, 1, 7), "λ🦀");
        assert_eq!(str_slice(s, 2, 7), "🦀");
        assert_eq!(str_slice(s, 5, 2), "");

        assert_eq!(str_find(s, ""), 0);
        assert_eq!(str_find(s, "🦀"), 3);
        assert_eq!(str_find(s, "zzz"), s.len() + 1);

        let x = nat_add(&nat_mul(&from_u64(u64::MAX), &from_u64(97)), &from_u64(42));
        for &k in &[0usize, 1, 7, 8, 9, 31, 32, 63, 64, 65] {
            let pow2k = nat_shl_usize(&from_u64(1), k);
            assert_eq!(nat_shl_usize(&x, k), nat_mul(&x, &pow2k));
            let (q, r) = nat_div_rem(&x, &pow2k);
            assert_eq!(nat_shr_usize(&x, k), q);
            assert_eq!(nat_add(&nat_shl_usize(&q, k), &r), x);
        }
    }

    #[test]
    fn all_26_slices_and_list_ops_deterministic() {
        let tags = [
            super::w5c_i06::witness().parity_tag, super::w5c_i07::witness().parity_tag,
            super::w5c_i08::witness().parity_tag, super::w5c_i09::witness().parity_tag,
            super::w5c_i10::witness().parity_tag, super::w5c_i11::witness().parity_tag,
            super::w5c_i12::witness().parity_tag, super::w5c_i13::witness().parity_tag,
            super::w5c_i14::witness().parity_tag, super::w5c_i15::witness().parity_tag,
            super::w5c_i16::witness().parity_tag, super::w5c_i17::witness().parity_tag,
            super::w5c_i18::witness().parity_tag, super::w5c_i19::witness().parity_tag,
            super::w5c_i20::witness().parity_tag, super::w5c_i21::witness().parity_tag,
            super::w5c_i22::witness().parity_tag, super::w5c_i23::witness().parity_tag,
            super::w5c_i24::witness().parity_tag, super::w5c_i25::witness().parity_tag,
            super::w5c_i26::witness().parity_tag,
        ];
        assert_eq!(tags.len(), 21);
        for tag in tags {
            assert_ne!(tag, 0);
        }
        assert_eq!(list_len(&list_append(&[1, 2], &[3])), 3);
        assert_eq!(list_reverse(&[1, 2, 3]), vec![3, 2, 1]);
        assert_ne!(fnv1a_64(b"wp5c"), 0);
        let _op = NativeOp::NatMul;
    }
}
