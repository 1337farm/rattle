//! W3-I35: Property tests — Atomic publication visibility across chunk boundaries.
#[cfg(test)]
mod tests {
    use crate::w3_i01::AppendVec;

    #[test]
    fn property_publication_matches_sealed_and_tail_visibility() {
        let (mut w, r) = AppendVec::<usize>::new(7, 20).expect("av").split();
        for i in 0..140 {
            w.push(i ^ 0x55AA).expect("push");
            let published = r.len();
            assert_eq!(published, i + 1);
            assert_eq!(r.try_get(published - 1), Some(i ^ 0x55AA));
            assert_eq!(r.try_get(published), None);
        }
    }
}
