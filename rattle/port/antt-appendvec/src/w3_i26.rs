//! W3-I26: Unit tests — Append operations.
#[cfg(test)]
mod tests {
    use crate::w3_i01::AppendVec;
    use crate::w3_i05::{append_many, append_one};

    #[test]
    fn unit_append_one_and_many() {
        let (mut w, r) = AppendVec::<u32>::new(3, 4).expect("av").split();
        assert_eq!(append_one(&mut w, 7), Ok(0));
        assert_eq!(append_many(&mut w, [8, 9, 10, 11]), Ok((1, 4)));
        assert_eq!(r.len(), 5);
        assert_eq!(r.sealed_chunk(0), Some(&[7, 8, 9][..]));
        assert_eq!(r.try_get(4), Some(11));
    }
}
