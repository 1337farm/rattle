//! W3-I27: Unit tests — Get operations (sealed vs tail parity).
#[cfg(test)]
mod tests {
    use crate::w3_i01::AppendVec;
    use crate::w3_i06::{get_locked_baseline, get_wait_free};

    #[test]
    fn unit_get_sealed_and_tail() {
        let (mut w, r) = AppendVec::<u64>::new(4, 4).expect("av").split();
        for i in 0..10u64 {
            w.push(i + 100).expect("push");
        }
        for i in 0..12 {
            assert_eq!(get_wait_free(&r, i), get_locked_baseline(&r, i));
        }
    }
}
