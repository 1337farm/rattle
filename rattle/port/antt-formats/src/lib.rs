#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

//! Pure-`std` port of `antt-formats` (`WP-5g`).

pub mod w5g_i01;
pub mod w5g_i02;
pub mod w5g_i03;
pub mod w5g_i04;
pub mod w5g_i05;
pub mod w5g_i06;
pub mod w5g_i07;
pub mod w5g_i08;
pub mod w5g_i09;
pub mod w5g_i10;
pub mod w5g_i11;
pub mod w5g_i12;
pub mod w5g_i13;
pub mod w5g_i14;
pub mod w5g_i15;
pub mod w5g_i16;
pub mod w5g_i17;
pub mod w5g_i18;
pub mod w5g_i19;
pub mod w5g_i20;
pub mod w5g_i21;
pub mod w5g_i22;
pub mod w5g_i23;
pub mod w5g_i24;
pub mod w5g_i25;
pub mod w5g_i26;

#[cfg(test)]
mod tests {
    use super::w5g_i01::{encode_archive, parse_archive, ArchiveEntry, ArchiveError};
    use super::w5g_i02::{seal_envelope_head, verify_envelope_head, EnvelopeError};
    use super::w5g_i03::{join_clusters, Cluster, PartIndex, PartIndexError};
    use super::w5g_i04::{encode_varint_a, encode_varint_b, may_rest_a, CsrGraph};

    #[test]
    fn inv1_archive_integrity_uniqueness_and_path_safety() {
        let entries = vec![
            ArchiveEntry { name: "Alpha".to_string(), body: b"body-a".to_vec() },
            ArchiveEntry { name: "Beta".to_string(), body: b"body-b".to_vec() },
        ];
        let mut raw = encode_archive(&entries).unwrap();
        assert_eq!(parse_archive(&raw).unwrap(), entries);
        raw[5] ^= 0xff;
        assert_eq!(parse_archive(&raw), Err(ArchiveError::DigestMismatch));

        let dup = vec![
            ArchiveEntry { name: "Alpha".to_string(), body: b"1".to_vec() },
            ArchiveEntry { name: "Alpha".to_string(), body: b"2".to_vec() },
        ];
        assert_eq!(encode_archive(&dup), Err(ArchiveError::DuplicateModule("Alpha".to_string())));

        let bad_path = vec![ArchiveEntry { name: "../escape".to_string(), body: b"x".to_vec() }];
        assert_eq!(encode_archive(&bad_path), Err(ArchiveError::InvalidModuleName));
    }

    #[test]
    fn inv2_envelope_head_uniqueness_and_sum_framing() {
        let head = seal_envelope_head(&["--@ shows 1", "--@ directory 2", "--@ content 3"]).unwrap();
        assert_eq!(verify_envelope_head(&head), Ok(()));
        let tampered = head.replacen("shows 1", "shows 9", 1);
        assert_eq!(verify_envelope_head(&tampered), Err(EnvelopeError::HeadSumMismatch));
        assert_eq!(
            seal_envelope_head(&["--@ shows 1", "--@ shows 2"]),
            Err(EnvelopeError::DuplicateSingletonKey("--@ shows".to_string()))
        );
        let trailing = format!("{head}--@ extra 1\n");
        assert_eq!(verify_envelope_head(&trailing), Err(EnvelopeError::HeadSumNotFinalLine));
    }

    #[test]
    fn inv3_part_index_sentinel_and_sorted_tables() {
        assert!(PartIndex::validate(vec![0, 2, 5], 5, vec!["a".into(), "b".into()], vec![1, 3]).is_ok());
        assert_eq!(
            PartIndex::validate(vec![0, 2, 4], 5, vec!["a".into()], vec![1]),
            Err(PartIndexError::SentinelMismatch)
        );
        assert_eq!(
            PartIndex::validate(vec![0, 4, 2, 5], 5, vec!["a".into()], vec![1]),
            Err(PartIndexError::NonMonotonicBegins)
        );
        assert_eq!(
            PartIndex::validate(vec![0, 5], 5, vec!["b".into(), "a".into()], vec![1]),
            Err(PartIndexError::UnsortedNames)
        );
        assert_eq!(
            PartIndex::validate(vec![0, 5], 5, vec!["a".into()], vec![3, 3]),
            Err(PartIndexError::UnsortedList)
        );
    }

    #[test]
    fn inv4_cluster_join_commutativity_and_left_out_conflict() {
        let full = Cluster {
            key: "k1".into(),
            left_out: false,
            needs: vec![1],
            outside: vec![2],
            items: vec![3],
            rows: vec![4],
            rests: vec![5],
        };
        let stub = Cluster {
            key: "k1".into(),
            left_out: true,
            needs: vec![],
            outside: vec![],
            items: vec![],
            rows: vec![],
            rests: vec![],
        };
        let ab = join_clusters(&[full.clone()], &[stub.clone()]).unwrap();
        let ba = join_clusters(&[stub.clone()], &[full.clone()]).unwrap();
        assert_eq!(ab, ba);
        assert_eq!(ab["k1"], full);

        let stub2 = Cluster { needs: vec![9], ..stub.clone() };
        assert_eq!(
            join_clusters(&[stub], &[stub2]),
            Err(PartIndexError::ConflictingCluster("k1".into()))
        );
    }

    #[test]
    fn abba_parity_varint_and_may_rest() {
        let mut buf_a = Vec::new();
        let mut buf_b = Vec::new();
        for v in [0u64, 1, 127, 128, 16_384, u64::MAX] {
            buf_a.extend_from_slice(&encode_varint_a(v));
            encode_varint_b(v, &mut buf_b);
        }
        assert_eq!(buf_a, buf_b);

        let adj = vec![vec![1, 2], vec![3], vec![3, 4], vec![], vec![1]];
        let csr = CsrGraph::from_adj(&adj);
        let a = may_rest_a(&adj, &[0]);
        let (mut st, mut wd, mut b) = (Vec::new(), Vec::new(), Vec::new());
        csr.may_rest_b(&[0], &mut st, &mut wd, &mut b);
        assert_eq!(a, b);
    }
}
