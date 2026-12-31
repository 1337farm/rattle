//! W3-I29: Unit tests — IsEmpty operations.
#[cfg(test)]
mod tests {
    use crate::w3_i01::AppendVec;
    use crate::w3_i08::{reader_is_empty, vec_is_empty, writer_is_empty};

    #[test]
    fn unit_is_empty_transitions() {
        let av = AppendVec::<u8>::new(2, 2).expect("av");
        assert!(vec_is_empty(&av));
        let (mut w, r) = av.split();
        assert!(writer_is_empty(&w));
        assert!(reader_is_empty(&r));
        w.push(9).expect("push");
        assert!(!writer_is_empty(&w));
        assert!(!reader_is_empty(&r));
    }
}
