#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

//! Pure-`std` port of `antt-elab` (`WP-5a`, Tier `T5`).

pub mod w5a_i01;
pub mod w5a_i02;
pub mod w5a_i03;
pub mod w5a_i04;
pub mod w5a_i05;
pub mod w5a_i06;
pub mod w5a_i07;
pub mod w5a_i08;
pub mod w5a_i09;
pub mod w5a_i10;
pub mod w5a_i11;
pub mod w5a_i12;
pub mod w5a_i13;
pub mod w5a_i14;
pub mod w5a_i15;
pub mod w5a_i16;
pub mod w5a_i17;
pub mod w5a_i18;
pub mod w5a_i19;
pub mod w5a_i20;
pub mod w5a_i21;
pub mod w5a_i22;
pub mod w5a_i23;
pub mod w5a_i24;
pub mod w5a_i25;
pub mod w5a_i26;
pub mod w5a_i27;
pub mod w5a_i28;
pub mod w5a_i29;
pub mod w5a_i30;
pub mod w5a_i31;
pub mod w5a_i32;
pub mod w5a_i33;
pub mod w5a_i34;
pub mod w5a_i35;
pub mod w5a_i36;
pub mod w5a_i37;
pub mod w5a_i38;
pub mod w5a_i39;
pub mod w5a_i40;
pub mod w5a_i41;
pub mod w5a_i42;
pub mod w5a_i43;
pub mod w5a_i44;
pub mod w5a_i45;
pub mod w5a_i46;
pub mod w5a_i47;
pub mod w5a_i48;
pub mod w5a_i49;
pub mod w5a_i50;
pub mod w5a_i51;
pub mod w5a_i52;
pub mod w5a_i53;
pub mod w5a_i54;
pub mod w5a_i55;
pub mod w5a_i56;
pub mod w5a_i57;
pub mod w5a_i58;
pub mod w5a_i59;
pub mod w5a_i60;

#[cfg(test)]
mod tests {
    use super::w5a_i01::*;
    use super::w5a_i02::*;
    use super::w5a_i03::*;
    use super::w5a_i04::*;
    use super::w5a_i05::*;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn inv1_atomic_write_and_cleanup() {
        let dir = std::env::temp_dir().join(format!("rattle_w5a_atomic_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let target: PathBuf = dir.join("sample.oantt");
        write_atomic(&target, b"ATR4-payload-v1").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"ATR4-payload-v1");
        write_atomic(&target, b"ATR4-payload-v2").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"ATR4-payload-v2");

        // Ensure no leftover .tmp files exist in dir.
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn inv2_exhaustive_reuse_validation_and_withheld_body() {
        let hdr = ArtifactHeader {
            kernel_id: "k1".to_string(),
            source_hash: 42,
            tables_hold: true,
            reads_section: ReadsSection::Complete,
            order_holds: true,
            reads: vec![
                RecordedRead { name: "M.A".to_string(), kind: ReadKind::Iface, digest: 10 },
                RecordedRead { name: "M.B".to_string(), kind: ReadKind::Body, digest: 20 },
            ],
        };
        assert_eq!(
            hdr.valid_for("k1", 42, |name, _| match name {
                "M.A" => DefBody::Present(10),
                _ => DefBody::Present(20),
            }),
            Ok(())
        );
        // Withheld body must invalidate reuse.
        assert_eq!(
            hdr.valid_for("k1", 42, |name, _| match name {
                "M.A" => DefBody::Present(10),
                _ => DefBody::Withheld,
            }),
            Err(ReuseInvalidation::StaleRead("M.B".to_string()))
        );
        assert_eq!(
            hdr.valid_for("k2", 42, |_, _| DefBody::Present(10)),
            Err(ReuseInvalidation::KernelMismatch)
        );
        let mut truncated = hdr.clone();
        truncated.reads_section = ReadsSection::Truncated;
        assert_eq!(
            truncated.valid_for("k1", 42, |_, _| DefBody::Present(10)),
            Err(ReuseInvalidation::IncompleteReads)
        );
    }

    #[test]
    fn inv3_trusted_admission_prefix_and_round_trip() {
        let mut ledger = TrustLedger::default();
        let good = AdmittedItem {
            qualified_name: "Core.Nat.add".to_string(),
            bodyless: false,
            digest: 99,
        };
        assert_eq!(ledger.admit_item("Core.Nat", &good, false, |_| Some(99)), Ok(()));
        assert_eq!(ledger.took_on_trust, vec!["Core.Nat.add".to_string()]);

        // Prefix violation rejected.
        let bad_prefix = AdmittedItem {
            qualified_name: "Core.NatExtra.add".to_string(),
            bodyless: false,
            digest: 99,
        };
        assert!(matches!(
            ledger.admit_item("Core.Nat", &bad_prefix, false, |_| Some(99)),
            Err(AdmissionError::PrefixViolation { .. })
        ));

        // Bodyless mismatch rejected.
        assert!(matches!(
            ledger.admit_item("Core.Nat", &good, true, |_| Some(99)),
            Err(AdmissionError::BodylessMismatch { .. })
        ));

        // Round-trip mismatch rejected.
        assert!(matches!(
            ledger.admit_item("Core.Nat", &good, false, |_| Some(100)),
            Err(AdmissionError::RoundTripMismatch { .. })
        ));
    }

    #[test]
    fn inv4_build_identity_and_digest_separation() {
        let id1 = BuildIdentity::from_optional_id(None);
        let id2 = BuildIdentity::from_optional_id(None);
        assert_ne!(id1.build_id, id2.build_id);
        assert!(id1.build_id.starts_with("unidentified-"));
        assert_eq!(id1.format, FORMAT);
        assert_eq!(id1.version, VERSION);

        let fx = non_crypto_hash(b"hello");
        let seal = seal_bytes(b"hello");
        assert_ne!(fx.0, 0);
        assert_eq!(seal.0.len(), 32);
    }

    #[test]
    fn inv5_deterministic_recorder_stands_and_unfold_ranks() {
        let mut r1 = ReadRecorder::with_capacity(8, 8, 128);
        r1.begin_group();
        r1.record("Z.b", 2, 200);
        r1.record("A.a", 1, 100);
        r1.record("A.a", 1, 100);
        let b1 = r1.seal_group("M").to_vec();

        let mut r2 = ReadRecorder::with_capacity(8, 8, 128);
        r2.begin_group();
        r2.record("A.a", 1, 100);
        r2.record("Z.b", 2, 200);
        let b2 = r2.seal_group("M").to_vec();
        assert_eq!(b1, b2);

        let stands = canonicalize_stands(vec![
            ("b".to_string(), "a".to_string()),
            ("a".to_string(), "0".to_string()),
            ("b".to_string(), "a".to_string()),
        ]);
        assert_eq!(stands.len(), 2);
        assert!(verify_strict_unfold_ranks(&[1, 2, 5, 9]));
        assert!(!verify_strict_unfold_ranks(&[1, 2, 2, 9]));
        assert!(!verify_strict_unfold_ranks(&[3, 2, 5]));

        assert!(super::w5a_i06::witness().ranks_valid);
        assert!(super::w5a_i30::witness().ranks_valid);
        assert!(super::w5a_i60::witness().ranks_valid);
    }
}
