//! W3-I38: Fuzz tests — Random gets (in-bounds & out-of-bounds parity).
#[cfg(test)]
mod tests {
    use crate::w3_i01::AppendVec;
    use crate::w3_i17::DetRng;

    #[test]
    fn fuzz_random_gets_parity() {
        let mut rng = DetRng::new(0xF002_0038);
        let (mut w, r) = AppendVec::<u64>::new(17, 32).expect("av").split();
        let n = 500usize;
        for i in 0..n {
            w.push((i as u64).wrapping_mul(2654435761)).expect("push");
        }
        for _ in 0..5000 {
            let idx = rng.next_usize(n + 100);
            assert_eq!(r.try_get(idx), r.try_get_locked_baseline(idx));
        }
    }
}
