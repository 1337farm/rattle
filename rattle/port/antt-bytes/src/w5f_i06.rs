#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    use crate::w5f_i01::{put_u128, put_u64, BytesMode, DecodeError, Reader};
    use crate::w5f_i02::{test_pattern, xxh64_oneshot};
    use crate::w5f_i03::{decode_reads, encode_reads, OwnedRead, ReadKind};
    use crate::w5f_i04::{read_record_field_pairs, validate_wire_frame, WireNode};
    use crate::w5f_i05::BytesWorkload;

    #[test]
    fn inv1_strict_leb128_bounds_and_canonicality() {
        // 10th byte > 1 overflows u64
        let overflow_u64 = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02];
        assert_eq!(Reader::new(&overflow_u64).uint(BytesMode::FastPath), Err(DecodeError::Overflow));

        // Overlong zero [0x80, 0x00] rejected
        assert_eq!(Reader::new(&[0x80, 0x00]).uint(BytesMode::FastPath), Err(DecodeError::NonCanonical));

        // Valid u64::MAX round-trips
        let mut buf = Vec::new();
        put_u64(&mut buf, u64::MAX);
        let mut r = Reader::new(&buf);
        assert_eq!(r.uint(BytesMode::FastPath), Ok(u64::MAX));
        assert_eq!(r.finish(), Ok(()));

        // Valid u128::MAX round-trips; 19th byte > 3 overflows
        let mut buf128 = Vec::new();
        put_u128(&mut buf128, u128::MAX);
        assert_eq!(Reader::new(&buf128).uint128(), Ok(u128::MAX));
        let mut bad128 = [0x80u8; 19];
        bad128[18] = 0x04;
        assert_eq!(Reader::new(&bad128).uint128(), Err(DecodeError::Overflow));
    }

    #[test]
    fn inv2_upfront_remaining_byte_bounds_for_recty_rec() {
        // Claims 100 pairs when only 4 bytes remain -> immediate Err(OutOfBounds)
        let mut buf = Vec::new();
        put_u64(&mut buf, 100);
        buf.extend_from_slice(&[1, 2, 3, 4]);
        let mut r = Reader::new(&buf);
        assert_eq!(read_record_field_pairs(&mut r, BytesMode::FastPath), Err(DecodeError::OutOfBounds));
    }

    #[test]
    fn inv3_and_inv4_structural_wire_frame_validation() {
        // Empty node list -> Ok(false) (supposes == false, no peek)
        assert_eq!(validate_wire_frame(&[], 0, 0), Ok(false));

        // Child(0) or Child(back > here) rejected
        assert_eq!(validate_wire_frame(&[WireNode::Child { back: 0 }], 0, 0), Err(DecodeError::OutOfBounds));
        assert_eq!(validate_wire_frame(&[WireNode::Child { back: 1 }], 0, 0), Err(DecodeError::OutOfBounds));

        // Out-of-bounds Term / NameRef / LevelRef rejected
        assert_eq!(validate_wire_frame(&[WireNode::Term { index: 1 }], 0, 0), Err(DecodeError::OutOfBounds));
        assert_eq!(validate_wire_frame(&[WireNode::NameRef { idx: 2 }], 1, 0), Err(DecodeError::OutOfBounds));
        assert_eq!(validate_wire_frame(&[WireNode::LevelRef { idx: 2 }], 0, 1), Err(DecodeError::OutOfBounds));

        // Valid frame accepted
        let valid = [WireNode::NameRef { idx: 0 }, WireNode::Child { back: 1 }];
        assert_eq!(validate_wire_frame(&valid, 0, 0), Ok(true));
    }

    #[test]
    fn inv5_order_independent_reads_and_trailing_byte_rejection() {
        let a = OwnedRead { name: "x".into(), kind: ReadKind::Def, hash: 10, owner: Some("m1".into()) };
        let b = OwnedRead { name: "x".into(), kind: ReadKind::Def, hash: 20, owner: Some("m2".into()) };
        let enc1 = encode_reads(&[a.clone(), b.clone()]);
        let enc2 = encode_reads(&[b.clone(), a.clone(), a.clone()]);
        assert_eq!(enc1, enc2);
        let dec = decode_reads(&enc1, BytesMode::FastPath).unwrap();
        assert_eq!(dec, vec![a, b]);

        // Trailing garbage byte rejected
        let mut with_tail = enc1.clone();
        with_tail.push(0x00);
        assert_eq!(decode_reads(&with_tail, BytesMode::FastPath), Err(DecodeError::TrailingBytes));

        // Reserved tags 3 and 4 rejected
        assert_eq!(ReadKind::from_tag(3), Err(DecodeError::InvalidTag(3)));
        assert_eq!(ReadKind::from_tag(4), Err(DecodeError::InvalidTag(4)));
    }

    #[test]
    fn abba_xxh64_and_workload_exact_parity() {
        let pat = test_pattern(100_003);
        let h_a = xxh64_oneshot(&pat, BytesMode::Baseline);
        let h_b = xxh64_oneshot(&pat, BytesMode::FastPath);
        assert_eq!(h_a, h_b);

        let w = BytesWorkload::generate();
        assert_eq!(w.run(BytesMode::Baseline), w.run(BytesMode::FastPath));
    }
}
