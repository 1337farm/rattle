//! W3-I22: Unit tests — AppendVec core lifecycle.
#[cfg(test)]
mod tests {
    use crate::w3_i01::{AppendVec, AppendVecError};

    #[test]
    fn unit_appendvec_lifecycle() {
        let av = AppendVec::<u64>::new(4, 4).expect("valid config");
        assert!(av.is_empty());
        assert_eq!(av.capacity(), 16);
        assert_eq!(av.chunk_len(), 4);
        assert_eq!(av.max_chunks(), 4);
        let (mut w, r) = av.split();
        for i in 0..16u64 {
            assert_eq!(w.push(i * 10), Ok(i as usize));
        }
        assert_eq!(w.push(999), Err(AppendVecError::CapacityExhausted { capacity: 16 }));
        assert_eq!(r.len(), 16);
        for i in 0..16 {
            assert_eq!(r.try_get(i), Some((i as u64) * 10));
            assert_eq!(r.try_get_locked_baseline(i), Some((i as u64) * 10));
        }
        assert_eq!(r.try_get(16), None);
    }
}
