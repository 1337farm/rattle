//! W3-I37: Fuzz tests — Random append patterns across varied chunk geometries.
#[cfg(test)]
mod tests {
    use crate::w3_i01::AppendVec;
    use crate::w3_i17::DetRng;

    #[test]
    fn fuzz_random_appends() {
        let mut rng = DetRng::new(0xF002_0037);
        for chunk_len in [1usize, 2, 3, 7, 16, 64] {
            let max_chunks = 16;
            let (mut w, r) = AppendVec::<u64>::new(chunk_len, max_chunks).expect("av").split();
            let count = chunk_len * max_chunks;
            for i in 0..count {
                let val = rng.next_u64();
                assert_eq!(w.push(val), Ok(i));
                assert_eq!(r.try_get(i), Some(val));
            }
            assert!(w.push(0).is_err());
        }
    }
}
