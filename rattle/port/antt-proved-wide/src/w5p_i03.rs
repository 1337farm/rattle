use crate::w5p_i01::{WideError, arith};

/// Algebraic laws: commutativity, `a == (a/b)*b + (a%b)`, `(a+b)-b == a`, `(a<<k)>>k == a`.
pub fn run_property_suite() -> Result<usize, WideError> {
    let pairs: [(&[u64], &[u64]); 4] = [
        (&[12345, 6789], &[999, 1]),
        (&[u64::MAX, 1], &[1 << 32]),
        (&[0, 0, 1], &[7]),
        (&[42], &[42]),
    ];
    for (a, b) in pairs {
        if arith(1, a, b)? != arith(1, b, a)? || arith(2, a, b)? != arith(2, b, a)? {
            return Err(WideError::Overflow);
        }
        let sum = arith(1, a, b)?;
        if arith(3, &sum, b)? != a.to_vec() {
            return Err(WideError::Overflow);
        }
        let q = arith(4, a, b)?;
        let r = arith(5, a, b)?;
        let qb = arith(2, &q, b)?;
        if arith(1, &qb, &r)? != a.to_vec() {
            return Err(WideError::Overflow);
        }
        let sh = arith(13, a, &[73])?;
        if arith(14, &sh, &[73])? != a.to_vec() {
            return Err(WideError::Overflow);
        }
    }
    Ok(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_wide_algebraic_laws() {
        assert_eq!(run_property_suite().unwrap(), 4);
    }
}
