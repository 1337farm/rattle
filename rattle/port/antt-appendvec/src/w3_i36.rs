//! W3-I36: Property tests — Multi-threaded reader/writer safety.
#[cfg(test)]
mod tests {
    use std::thread;
    use crate::w3_i01::AppendVec;
    use crate::w3_i14::verify_thread_safety_bounds;

    #[test]
    fn property_concurrent_single_writer_multi_reader() {
        verify_thread_safety_bounds();
        let (mut w, r) = AppendVec::<u64>::new(32, 64).expect("av").split();
        let total = 2048usize;
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let reader = r.clone();
                thread::spawn(move || {
                    loop {
                        let len = reader.len();
                        if len > 0 {
                            let last = len - 1;
                            assert_eq!(reader.try_get(last), Some((last as u64) * 3 + 1));
                            assert_eq!(reader.try_get(0), Some(1));
                        }
                        if len >= total {
                            break;
                        }
                        thread::yield_now();
                    }
                })
            })
            .collect();
        for i in 0..total {
            w.push((i as u64) * 3 + 1).expect("push");
        }
        for h in handles {
            h.join().expect("reader thread clean");
        }
    }
}
