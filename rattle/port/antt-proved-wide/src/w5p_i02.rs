use crate::w5p_i01::{WideError, arith, successor};

pub fn run_unit_suite() -> Result<usize, WideError> {
    if successor(0)? != 1 || successor(254)? != 255 || successor(255) != Err(WideError::Overflow) {
        return Err(WideError::Overflow);
    }
    if arith(1, &[u64::MAX], &[1])? != vec![0, 1] {
        return Err(WideError::Overflow);
    }
    if arith(2, &[7], &[1 << 10])? != vec![7 << 10] {
        return Err(WideError::Overflow);
    }
    if arith(3, &[5], &[10])? != Vec::<u64>::new() {
        return Err(WideError::Overflow);
    }
    if arith(4, &[100], &[])? != Vec::<u64>::new() || arith(5, &[100], &[])? != vec![100] {
        return Err(WideError::Overflow);
    }
    if arith(6, &[1], &[2])? != Vec::<u64>::new()
        || arith(6, &[2], &[2])? != vec![1]
        || arith(6, &[3], &[2])? != vec![2]
    {
        return Err(WideError::Overflow);
    }
    if arith(7, &[2], &[64])? != vec![0, 1] || arith(7, &[3], &[5])? != vec![243] {
        return Err(WideError::Overflow);
    }
    if arith(8, &[9], &[4])? != vec![4] || arith(9, &[9], &[4])? != vec![9] {
        return Err(WideError::Overflow);
    }
    if arith(10, &[0b1100], &[0b1010])? != vec![0b1000]
        || arith(11, &[0b1100], &[0b1010])? != vec![0b1110]
        || arith(12, &[0b1100], &[0b1010])? != vec![0b0110]
    {
        return Err(WideError::Overflow);
    }
    if arith(13, &[1], &[64])? != vec![0, 1] || arith(14, &[0, 1], &[64])? != vec![1] {
        return Err(WideError::Overflow);
    }
    if arith(15, &[8], &[])? != vec![3] || arith(99, &[1], &[2])? != Vec::<u64>::new() {
        return Err(WideError::Overflow);
    }
    Ok(16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_wide_all_15_ops() {
        assert_eq!(run_unit_suite().unwrap(), 16);
    }
}
