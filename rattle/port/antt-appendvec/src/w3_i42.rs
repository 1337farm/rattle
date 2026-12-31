//! W3-I42: Variant tests — Edge cases (zero-sized types, single-item chunks, error configs).
#[cfg(test)]
mod tests {
    use crate::w3_i01::{AppendVec, AppendVecConfig, AppendVecError};

    #[test]
    fn variant_edge_cases() {
        assert_eq!(AppendVec::<u8>::new(0, 4).unwrap_err(), AppendVecError::ZeroChunkLen);
        assert_eq!(AppendVec::<u8>::new(4, 0).unwrap_err(), AppendVecError::ZeroSpineLen);
        assert_eq!(
            AppendVec::<u8>::with_config(AppendVecConfig::new(usize::MAX, 2, 1)).unwrap_err(),
            AppendVecError::CapacityOverflow
        );
        let (mut w, r) = AppendVec::<()>::new(1, 3).expect("zst").split();
        assert_eq!(w.push(()), Ok(0));
        assert_eq!(w.push(()), Ok(1));
        assert_eq!(r.try_get(1), Some(()));
    }
}
