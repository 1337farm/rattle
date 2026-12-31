//! W3-I39: Fuzz tests — Concurrent random access across sealed and tail boundary transitions.
#[cfg(test)]
mod tests {
    use std::thread;
    use crate::w3_i01::AppendVec;
    use crate::w3_i17::DetRng;

    #[test]
    fn fuzz_concurrent_access_boundary_transitions() {
        let (mut w, r) = AppendVec::<u64>::new(8, 256).expect("av").split();
        let target = 2048usize;
        let readers: Vec<_> = (0..4)
            .map(|tid| {
                let rd = r.clone();
                thread::spawn(move || {
                    let mut rng = DetRng::new(0xF002_0039 ^ (tid as u64 + 1));
                    while rd.len() < target {
                        let cur = rd.len();
                        if cur > 0 {
                            let idx = rng.next_usize(cur);
                            let got = rd.try_get(idx);
                            assert_eq!(got, Some((idx as u64) ^ 0xDEAD_BEEF));
                        }
                    }
                })
            })
            .collect();
        for i in 0..target {
            w.push((i as u64) ^ 0xDEAD_BEEF).expect("push");
        }
        for h in readers {
            h.join().expect("reader join");
        }
    }
}
