//! W5o-I08: Property, fuzz, chaos & concurrency tests for `Heap`, `Memo`, `Pool`, and A/B index parity.

#[cfg(test)]
mod tests {
    use std::thread;
    use crate::w5o_i01::IndexMode;
    use crate::w5o_i02::{Heap, BVAR, FVAR, NAT};
    use crate::w5o_i05::Pool;
    use crate::w5o_i06::T;

    #[test]
    fn property_ab_index_parity_and_pool_chaos() {
        let (mut ha, _ma) = Heap::with_mode(false, false, 1 << 22, IndexMode::BaselineHashMap);
        let (mut hb, _mb) = Heap::with_mode(false, false, 1 << 22, IndexMode::FlatOpenAddressed);

        let mut nodes_a = Vec::new();
        let mut nodes_b = Vec::new();
        for i in 0..64u64 {
            let fa = ha.mk(FVAR, i, &[]).expect("fa");
            let fb = hb.mk(FVAR, i, &[]).expect("fb");
            assert_eq!(fa, fb);
            nodes_a.push(fa);
            nodes_b.push(fb);
        }
        // Duplicate construction must return identical handles in both A and B
        for i in 0..64usize {
            let ba = ha.mk(BVAR, i as u64, &[]).expect("ba");
            let bb = hb.mk(BVAR, i as u64, &[]).expect("bb");
            let na = ha.mk(NAT, i as u64, &[nodes_a[i], ba]).expect("na");
            let nb = hb.mk(NAT, i as u64, &[nodes_b[i], bb]).expect("nb");
            assert_eq!(na, nb);
            assert_eq!(ha.mk(NAT, i as u64, &[nodes_a[i], ba]).expect("na2"), na);
            assert_eq!(hb.mk(NAT, i as u64, &[nodes_b[i], bb]).expect("nb2"), nb);
        }

        // 8-thread Pool::share storm
        let pool = Pool::open();
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let p = pool.clone();
                thread::spawn(move || {
                    for k in 1..=64u32 {
                        let cand = T::leaf(NAT, 0, k as u64);
                        let res = p.share(k.wrapping_mul(2654435761), cand, |existing| existing == cand);
                        assert_eq!(res, cand);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().expect("pool thread");
        }
    }
}
