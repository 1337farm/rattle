#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

//! Pure-`std` port of `antt/kernels/proved/` (`WP-6 T2`).

pub mod w6_i21;
pub mod w6_i22;
pub mod w6_i23;
pub mod w6_i24;
pub mod w6_i25;
pub mod w6_i26;
pub mod w6_i27;
pub mod w6_i28;
pub mod w6_i29;
pub mod w6_i30;
pub mod w6_i31;
pub mod w6_i32;
pub mod w6_i33;
pub mod w6_i34;
pub mod w6_i35;
pub mod w6_i36;
pub mod w6_i37;
pub mod w6_i38;
pub mod w6_i39;
pub mod w6_i40;

#[cfg(test)]
mod tests {
    use super::w6_i21::{BodyKind, KernelError, MemoTable, SessionItem, SessionTable};
    use super::w6_i22::{AdviceState, Door, PackedBody};
    use super::w6_i23::{verify_cone_a, CertNode, DenseConeScratch};

    #[test]
    fn inv1_memo_invalidation_across_stage_change() {
        let mut memo = MemoTable::default();
        memo.check.insert(42, true);
        memo.set_stage(1);
        assert!(memo.check.is_empty());
    }

    #[test]
    fn inv2_trusted_containment_and_census_completeness() {
        let mut tbl = SessionTable::default();
        assert_eq!(
            tbl.commit(SessionItem {
                id: 1,
                arity: 0,
                ty_digest: 10,
                body: BodyKind::BindSort,
                trusted: true,
                height: 1,
                deps: vec![],
            }),
            Err(KernelError::TrustedBindRejected)
        );
        tbl.commit(SessionItem {
            id: 2,
            arity: 0,
            ty_digest: 11,
            body: BodyKind::Axiom,
            trusted: true,
            height: 1,
            deps: vec![],
        }).unwrap();
        tbl.commit(SessionItem {
            id: 3,
            arity: 0,
            ty_digest: 12,
            body: BodyKind::ShelvedStub(0),
            trusted: false,
            height: 2,
            deps: vec![2],
        }).unwrap();
        let c = tbl.census(&[3]);
        assert_eq!(c.on_trust, 1);
        assert_eq!(c.without_a_body, vec![2, 3]);
    }

    #[test]
    fn inv3_frame_atomicity_and_door_poisoning() {
        let mut d = Door::default();
        assert_eq!(d.exchange(&[1, 1, 0xaa]), Ok(1));
        assert_eq!(d.exchange(&[1, 1, 0xaa, 0xff]), Err(KernelError::NoFrameTrailingBytes));
        assert_eq!(d.exchange(&[1, 1, 0xaa]), Err(KernelError::DoorPoisoned));
    }

    #[test]
    fn inv4_packed_tamper_and_gift_cycle_rejection() {
        let mut p = PackedBody::pack(b"Nat", b"zero");
        assert!(p.verify_roundtrip().is_ok());
        p.code[5] ^= 1;
        assert_eq!(p.verify_roundtrip(), Err(KernelError::PackedTampered));

        let mut tbl = SessionTable::default();
        tbl.commit(SessionItem {
            id: 10,
            arity: 1,
            ty_digest: 77,
            body: BodyKind::Axiom,
            trusted: false,
            height: 1,
            deps: vec![],
        }).unwrap();
        assert_eq!(tbl.give(10, 2, 77, 99, vec![]), Err(KernelError::GiftSignatureMismatch));
        assert_eq!(tbl.give(10, 1, 77, 99, vec![10]), Err(KernelError::CycleOrHeightViolation));
    }

    #[test]
    fn inv5_seal_isolation_and_non_wrapping_tick() {
        let mut adv = AdviceState::default();
        adv.unsealed_lawful = true;
        adv.begin_task(100);
        assert!(!adv.can_open_seal(7, false));
        adv.spent = u64::MAX - 1;
        adv.limit = u64::MAX;
        assert_eq!(adv.tick(4), Err(KernelError::WorkLimitExceeded));
    }

    #[test]
    fn abba_parity_cone_verifier() {
        let nodes = vec![
            CertNode { id: 0, height: 1, deps: vec![] },
            CertNode { id: 1, height: 2, deps: vec![0] },
            CertNode { id: 2, height: 3, deps: vec![0, 1] },
        ];
        let a = verify_cone_a(&nodes, &[2]);
        let mut sc = DenseConeScratch::default();
        let b = sc.verify_cone_b(&nodes, &[2]);
        assert_eq!(a, b);
    }
}
