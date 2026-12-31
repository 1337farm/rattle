//! Pre-execution `Nat` cost gating and overflow-free `POW` / `SHIFT_LEFT` / `SHIFT_RIGHT` (`WP-5c`, Verifier Invariant 2).

use crate::w5c_i01::{bit_len, from_u64, nat_mul, nat_shl_usize, nat_shr_usize, to_u64_exact, trim_le};

/// Hard cap on output bit-length for `POW` and `SHIFT_LEFT` (`1 << 30` bits = 128 MiB).
pub const MAX_POWER_BITS: u64 = 1u64 << 30;

/// Cost-gating error when an operation exceeds budget or `MAX_POWER_BITS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostError {
    BudgetExceeded { estimated: u64, limit: u64 },
}

/// Overflow-free pre-execution cost estimate for `POW(base, exp)`.
pub fn estimate_pow_cost(base: &[u8], exp: &[u8]) -> u64 {
    let mut b = base.to_vec();
    trim_le(&mut b);
    let mut e = exp.to_vec();
    trim_le(&mut e);
    // 0^0 == 1, 0^huge == 0, 1^huge == 1 -> O(1) cost.
    if e.is_empty() || b.is_empty() || (b.len() == 1 && b[0] == 1) {
        return 1;
    }
    let Some(e_u64) = to_u64_exact(&e) else {
        return u64::MAX;
    };
    let b_bits = bit_len(&b);
    let est_bits = b_bits.saturating_mul(e_u64);
    if est_bits > MAX_POWER_BITS {
        return u64::MAX;
    }
    est_bits.max(1)
}

/// Overflow-free `POW(base, exp)` guarded by `budget`.
pub fn nat_pow_gated(base: &[u8], exp: &[u8], budget: u64) -> Result<Vec<u8>, CostError> {
    let estimated = estimate_pow_cost(base, exp);
    if estimated > budget {
        return Err(CostError::BudgetExceeded {
            estimated,
            limit: budget,
        });
    }
    let mut b = base.to_vec();
    trim_le(&mut b);
    let mut e = exp.to_vec();
    trim_le(&mut e);
    if e.is_empty() {
        return Ok(from_u64(1));
    }
    if b.is_empty() {
        return Ok(Vec::new());
    }
    if b.len() == 1 && b[0] == 1 {
        return Ok(from_u64(1));
    }
    let mut exp_val = to_u64_exact(&e).unwrap_or(0);
    let mut acc = from_u64(1);
    let mut cur = b;
    while exp_val > 0 {
        if (exp_val & 1) == 1 {
            acc = nat_mul(&acc, &cur);
        }
        exp_val >>= 1;
        if exp_val > 0 {
            cur = nat_mul(&cur, &cur);
        }
    }
    Ok(acc)
}

/// Overflow-free pre-execution cost estimate for `SHIFT_LEFT(a, shift)`.
pub fn estimate_shl_cost(a: &[u8], shift: &[u8]) -> u64 {
    let a_bits = bit_len(a);
    if a_bits == 0 {
        return 1;
    }
    let Some(s_u64) = to_u64_exact(shift) else {
        return u64::MAX;
    };
    let total = a_bits.saturating_add(s_u64);
    if total > MAX_POWER_BITS {
        return u64::MAX;
    }
    total.max(1)
}

/// Cost-gated `SHIFT_LEFT(a, shift)`.
pub fn nat_shl_gated(a: &[u8], shift: &[u8], budget: u64) -> Result<Vec<u8>, CostError> {
    let estimated = estimate_shl_cost(a, shift);
    if estimated > budget {
        return Err(CostError::BudgetExceeded {
            estimated,
            limit: budget,
        });
    }
    if bit_len(a) == 0 {
        return Ok(Vec::new());
    }
    let s = to_u64_exact(shift).unwrap_or(0) as usize;
    Ok(nat_shl_usize(a, s))
}

/// Allocation-free `SHIFT_RIGHT(a, shift)` when `shift >= 2^64` or `shift >= bit_len(a)`.
pub fn nat_shr_total(a: &[u8], shift: &[u8]) -> Vec<u8> {
    let Some(s_u64) = to_u64_exact(shift) else {
        return Vec::new();
    };
    if s_u64 >= bit_len(a) {
        return Vec::new();
    }
    nat_shr_usize(a, s_u64 as usize)
}
