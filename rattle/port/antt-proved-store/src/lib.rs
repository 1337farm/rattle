#![forbid(unsafe_code)]
#![deny(missing_debug_implementations)]

pub mod w5o_i01;
pub mod w5o_i02;
pub mod w5o_i03;
pub mod w5o_i04;
pub mod w5o_i05;
pub mod w5o_i06;
pub mod w5o_i07;
pub mod w5o_i08;
pub mod w5o_i09;
pub mod w5o_i10;
pub mod w5o_i11;
pub mod w5o_i12;
pub mod w5o_i13;
pub mod w5o_i14;
pub mod w5o_i15;
pub mod w5o_i16;
pub mod w5o_i17;
pub mod w5o_i18;
pub mod w5o_i19;
pub mod w5o_i20;
pub mod w5o_i21;
pub mod w5o_i22;
pub mod w5o_i23;
pub mod w5o_i24;
pub mod w5o_i25;
pub mod w5o_i26;

pub use w5o_i01::{FlatTable, HintIndex, HintIndexBaseline, IndexMode, NoRoom};
pub use w5o_i06::{Arena, Cells, Full, NodeRecord, StoreError, T};
pub use w5o_i05::Pool;
pub use w5o_i02::{Heap, Memo, BINDERS, BRIEF, BVAR, CLO, FVAR, NAT, NONE, PARAM, WCLO};

#[cfg(test)]
mod wave_v2_tests {
    use crate::{Heap, IndexMode, Pool, BVAR, NAT, T};

    #[test]
    fn mk_marked_preserves_free_vars_above_64_when_count_exceeds_64() {
        for mode in [IndexMode::FlatOpenAddressed, IndexMode::BaselineHashMap] {
            let (mut h, _m) = Heap::with_mode(false, false, 1 << 20, mode);
            let kids: Vec<T> = (64usize..129)
                .map(|i| h.mk(BVAR, i as u64, &[]).expect("bvar"))
                .collect();
            let n = h.mk(NAT, 0, &kids).expect("node n");
            let p = h.mk(NAT, 1, &[n]).expect("node p");
            assert!(!p.closed(), "open term with >64 far vars misclassified as closed in {mode:?}");
        }
    }

    #[test]
    fn memo_cell_kind_ge_2_does_not_alias_inline_slots() {
        let (mut h, mut m) = Heap::with_mode(false, false, 1 << 20, IndexMode::FlatOpenAddressed);
        let a = h.mk(NAT, 1, &[]).expect("a");
        let cx = h.mk(NAT, 2, &[]).expect("cx");
        let v0 = h.mk(NAT, 10, &[]).expect("v0");
        let v2 = h.mk(NAT, 20, &[]).expect("v2");
        m.set_cell(&mut h, 0, cx, a, v0);
        assert_eq!(m.cell(&h, 0, cx, a), v0);
        assert_eq!(m.cell(&h, 2, cx, a), T::NONE);
        m.set_cell(&mut h, 2, cx, a, v2);
        assert_eq!(m.cell(&h, 0, cx, a), v0);
        assert_eq!(m.cell(&h, 2, cx, a), v2);
    }

    #[test]
    fn pool_handles_tag_zero_node_and_ignores_none() {
        let pool = Pool::open();
        assert_eq!(pool.share(0x1234_5678, T::NONE, |_| true), T::NONE);
        let cand = T::node(0, 0, false, 1, 1);
        assert_ne!(cand, T::NONE);
        let first = pool.share(0xabcd_ef01, cand, |t| t == cand);
        assert_eq!(first, cand);
        let second = pool.share(0xabcd_ef01, cand, |t| t == cand);
        assert_eq!(second, cand);
    }
}
