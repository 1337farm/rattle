//! W3-I28: Unit tests — Len operations.
#[cfg(test)]
mod tests {
    use crate::w3_i01::AppendVec;
    use crate::w3_i07::{reader_len, vec_len, writer_len};

    #[test]
    fn unit_len_consistency() {
        let av = AppendVec::<u8>::new(2, 4).expect("av");
        assert_eq!(vec_len(&av), 0);
        let (mut w, r) = av.split();
        w.push(1).expect("p1");
        w.push(2).expect("p2");
        w.push(3).expect("p3");
        assert_eq!(writer_len(&w), 3);
        assert_eq!(reader_len(&r), 3);
    }
}
