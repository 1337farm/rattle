//! W3-I34: Property tests — Append-only immutability invariant.
#[cfg(test)]
mod tests {
    use crate::w3_i01::AppendVec;
    use crate::w3_i17::DetRng;

    #[test]
    fn property_append_only_prefix_never_mutates() {
        let mut rng = DetRng::new(0xA11CE_0034);
        let (mut w, r) = AppendVec::<u64>::new(16, 32).expect("av").split();
        let mut mirror = Vec::new();
        for _ in 0..400 {
            let v = rng.next_u64();
            let idx = w.push(v).expect("push");
            assert_eq!(idx, mirror.len());
            mirror.push(v);
            for check_idx in [0, mirror.len() / 2, mirror.len() - 1] {
                assert_eq!(r.try_get(check_idx), Some(mirror[check_idx]));
            }
        }
    }
}
