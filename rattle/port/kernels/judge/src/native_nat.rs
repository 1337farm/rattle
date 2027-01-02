//! Pure-`std` metered native `Nat` arithmetic backed by `bigint::BigUint`.
//! Replaces `num-bigint` in `kernels/judge` native arithmetic rules with zero external deps.

use crate::bigint::{BigUint, MAX_BIGUINT_LIMBS};
use crate::w6_i20::{JudgeStop, Limit, Meter, No};

/// Supported primitive `Nat` operations for kernel reduction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NatOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
}

/// Evaluates a primitive `BigUint` operation under `meter` and `MAX_BIGUINT_LIMBS` bounds.
/// Division/modulo by zero returns `Err(JudgeStop::Refusal(No::TypeMismatch))` (fail-closed).
/// Subtraction underflow (`a < b`) saturates to `0` matching Lean/AnTT `Nat.sub`.
pub fn eval_nat_op(
    op: NatOp,
    a: &BigUint,
    b: &BigUint,
    meter: &mut Meter,
) -> Result<BigUint, JudgeStop> {
    meter.tick(1)?;
    match op {
        NatOp::Add => {
            let res = a.add(b);
            if res.to_le_bytes().len() > MAX_BIGUINT_LIMBS * 4 {
                return Err(JudgeStop::Limit(Limit::Memory));
            }
            Ok(res)
        }
        NatOp::Sub => Ok(a.sub_checked(b).unwrap_or(BigUint::ZERO)),
        NatOp::Mul => {
            let res = a.mul(b);
            if res.to_le_bytes().len() > MAX_BIGUINT_LIMBS * 4 {
                return Err(JudgeStop::Limit(Limit::Memory));
            }
            Ok(res)
        }
        NatOp::Div => {
            let (q, _) = a
                .div_rem(b)
                .ok_or(JudgeStop::Refusal(No::TypeMismatch))?;
            Ok(q)
        }
        NatOp::Mod => {
            let (_, r) = a
                .div_rem(b)
                .ok_or(JudgeStop::Refusal(No::TypeMismatch))?;
            Ok(r)
        }
        NatOp::Pow => {
            let exp_bytes = b.to_le_bytes();
            if exp_bytes.len() > 4 {
                return Err(JudgeStop::Limit(Limit::Memory));
            }
            let mut buf = [0u8; 4];
            for (dst, src) in buf.iter_mut().zip(exp_bytes.iter()) {
                *dst = *src;
            }
            let exp = u32::from_le_bytes(buf);
            a.checked_pow_u32(exp).ok_or(JudgeStop::Limit(Limit::Memory))
        }
    }
}

/// Converts a `BigUint` to `u64` if it fits without truncation.
pub fn biguint_to_u64(n: &BigUint) -> Option<u64> {
    let bytes = n.to_le_bytes();
    if bytes.len() > 8 {
        return None;
    }
    let mut buf = [0u8; 8];
    for (dst, src) in buf.iter_mut().zip(bytes.iter()) {
        *dst = *src;
    }
    Some(u64::from_le_bytes(buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_nat_ops_beyond_u64_and_sat_sub() {
        let mut meter = Meter::new(100, 64);
        let a = BigUint::from_u64(u64::MAX);
        let one = BigUint::from_u64(1);
        let sum = eval_nat_op(NatOp::Add, &a, &one, &mut meter).expect("add");
        assert_eq!(sum.to_dec_str(), "18446744073709551616");
        assert_eq!(biguint_to_u64(&sum), None);
        assert_eq!(biguint_to_u64(&a), Some(u64::MAX));

        // Saturating Nat.sub: 1 - u64::MAX == 0
        let sat = eval_nat_op(NatOp::Sub, &one, &a, &mut meter).expect("sub");
        assert!(sat.is_zero());

        // Mul + Div + Mod roundtrip > u64::MAX
        let prod = eval_nat_op(NatOp::Mul, &sum, &BigUint::from_u64(3), &mut meter).expect("mul");
        let q = eval_nat_op(NatOp::Div, &prod, &BigUint::from_u64(3), &mut meter).expect("div");
        let r = eval_nat_op(NatOp::Mod, &prod, &BigUint::from_u64(3), &mut meter).expect("mod");
        assert_eq!(q, sum);
        assert!(r.is_zero());

        // Pow 2^128
        let p = eval_nat_op(
            NatOp::Pow,
            &BigUint::from_u64(2),
            &BigUint::from_u64(128),
            &mut meter,
        )
        .expect("pow");
        assert_eq!(p.to_dec_str(), "340282366920938463463374607431768211456");
    }

    #[test]
    fn native_nat_ops_fail_closed_on_div_zero_and_pow_bounds() {
        let mut meter = Meter::new(100, 64);
        let five = BigUint::from_u64(5);
        assert_eq!(
            eval_nat_op(NatOp::Div, &five, &BigUint::ZERO, &mut meter),
            Err(JudgeStop::Refusal(No::TypeMismatch))
        );
        assert_eq!(
            eval_nat_op(NatOp::Mod, &five, &BigUint::ZERO, &mut meter),
            Err(JudgeStop::Refusal(No::TypeMismatch))
        );
        assert_eq!(
            eval_nat_op(
                NatOp::Pow,
                &BigUint::from_u64(2),
                &BigUint::from_u64(100_000),
                &mut meter
            ),
            Err(JudgeStop::Limit(Limit::Memory))
        );
        let mut zero_meter = Meter::new(0, 64);
        assert_eq!(
            eval_nat_op(NatOp::Add, &five, &five, &mut zero_meter),
            Err(JudgeStop::Limit(Limit::Steps))
        );
    }
}
