//! W3-I41: Chaos tests — High-contention thread races on `AtomicIndex` and `AppendVec`.
#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::thread;
    use crate::w3_i02::{hash_bytes_u64, AtomicIndex};

    #[test]
    fn chaos_atomic_index_concurrent_cas_races() {
        let idx = Arc::new(AtomicIndex::with_capacity(512).expect("idx"));
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let idx_c = Arc::clone(&idx);
                thread::spawn(move || {
                    for k in 0..128u32 {
                        let key = format!("shared-key-{k}");
                        let h = hash_bytes_u64(key.as_bytes());
                        let got = idx_c
                            .get_or_insert_with(h, k as usize, |existing| existing == k)
                            .expect("insert");
                        assert_eq!(got, k);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().expect("join");
        }
        assert_eq!(idx.len(), 128);
    }
}
