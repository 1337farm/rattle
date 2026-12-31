use std::cmp::Ordering;
use std::fmt;

use crate::w5p_i06::{div_rem, mask_low_bits, shl_bits, shr_bits};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WideError {
    Overflow,
    ExponentTooLarge,
    ShiftTooLarge,
}

impl fmt::Display for WideError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overflow => f.write_str("wide_overflow"),
            Self::ExponentTooLarge => f.write_str("wide_exponent_too_large"),
            Self::ShiftTooLarge => f.write_str("wide_shift_too_large"),
        }
    }
}

impl std::error::Error for WideError {}

pub fn successor(n: u8) -> Result<u8, WideError> {
    n.checked_add(1).ok_or(WideError::Overflow)
}

#[inline]
pub fn trim_slice(mut limbs: &[u64]) -> &[u64] {
    while let Some(&0) = limbs.last() {
        limbs = limbs.get(..limbs.len().saturating_sub(1)).unwrap_or(&[]);
    }
    limbs
}

#[inline]
pub fn trim_limbs(limbs: &mut Vec<u64>) {
    while matches!(limbs.last(), Some(&0)) {
        limbs.pop();
    }
}

#[inline]
pub fn bit_len(limbs: &[u64]) -> u64 {
    let s = trim_slice(limbs);
    match s.last() {
        None => 0,
        Some(&top) => {
            let full = (s.len().saturating_sub(1) as u64).saturating_mul(64);
            full.saturating_add(64 - top.leading_zeros() as u64)
        }
    }
}

/// Returns `Some(k)` iff `s == 2^k` (exactly one bit set across all limbs).
#[inline]
pub fn exact_pow2(limbs: &[u64]) -> Option<usize> {
    let s = trim_slice(limbs);
    if s.is_empty() {
        return None;
    }
    let last_idx = s.len().checked_sub(1)?;
    for &w in s.get(..last_idx)? {
        if w != 0 {
            return None;
        }
    }
    let top = *s.get(last_idx)?;
    if top.is_power_of_two() {
        last_idx
            .checked_mul(64)?
            .checked_add(top.trailing_zeros() as usize)
    } else {
        None
    }
}

pub fn cmp_limbs(a: &[u64], b: &[u64]) -> Ordering {
    let a = trim_slice(a);
    let b = trim_slice(b);
    match a.len().cmp(&b.len()) {
        Ordering::Equal => {
            for i in (0..a.len()).rev() {
                let av = a.get(i).copied().unwrap_or(0);
                let bv = b.get(i).copied().unwrap_or(0);
                match av.cmp(&bv) {
                    Ordering::Equal => continue,
                    non_eq => return non_eq,
                }
            }
            Ordering::Equal
        }
        non_eq => non_eq,
    }
}

pub fn add_limbs(a: &[u64], b: &[u64]) -> Vec<u64> {
    let a = trim_slice(a);
    let b = trim_slice(b);
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n + 1);
    let mut carry: u128 = 0;
    for i in 0..n {
        let av = a.get(i).copied().unwrap_or(0) as u128;
        let bv = b.get(i).copied().unwrap_or(0) as u128;
        let sum = av + bv + carry;
        out.push(sum as u64);
        carry = sum >> 64;
    }
    if carry != 0 {
        out.push(carry as u64);
    }
    trim_limbs(&mut out);
    out
}

pub fn sub_saturating(a: &[u64], b: &[u64]) -> Vec<u64> {
    let a = trim_slice(a);
    let b = trim_slice(b);
    if cmp_limbs(a, b) != Ordering::Greater {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(a.len());
    let mut borrow: u128 = 0;
    for i in 0..a.len() {
        let av = a.get(i).copied().unwrap_or(0) as u128;
        let bv = (b.get(i).copied().unwrap_or(0) as u128) + borrow;
        if av >= bv {
            out.push((av - bv) as u64);
            borrow = 0;
        } else {
            out.push((((1u128 << 64) + av) - bv) as u64);
            borrow = 1;
        }
    }
    trim_limbs(&mut out);
    out
}

pub fn mul_limbs(a: &[u64], b: &[u64]) -> Vec<u64> {
    let a = trim_slice(a);
    let b = trim_slice(b);
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; a.len() + b.len()];
    for (i, &av) in a.iter().enumerate() {
        let mut carry: u128 = 0;
        for (j, &bv) in b.iter().enumerate() {
            let idx = i + j;
            let cur = out.get(idx).copied().unwrap_or(0) as u128;
            let prod = (av as u128) * (bv as u128) + cur + carry;
            if let Some(slot) = out.get_mut(idx) {
                *slot = prod as u64;
            }
            carry = prod >> 64;
        }
        if let Some(slot) = out.get_mut(i + b.len()) {
            *slot = (*slot).wrapping_add(carry as u64);
        }
    }
    trim_limbs(&mut out);
    out
}

fn to_u32_count(b: &[u64]) -> Result<u32, WideError> {
    let s = trim_slice(b);
    match s {
        [] => Ok(0),
        [v] => u32::try_from(*v).map_err(|_| WideError::ShiftTooLarge),
        _ => Err(WideError::ShiftTooLarge),
    }
}

fn pow_limbs(a: &[u64], exp: u32) -> Result<Vec<u64>, WideError> {
    let a = trim_slice(a);
    if exp == 0 {
        return Ok(vec![1]);
    }
    if a.is_empty() {
        return Ok(Vec::new());
    }
    if a == [1] {
        return Ok(vec![1]);
    }
    if a == [2] {
        return shl_bits(&[1], exp as usize);
    }
    let mut base = a.to_vec();
    let mut acc = vec![1u64];
    let mut e = exp;
    while e > 0 {
        if (e & 1) == 1 {
            acc = mul_limbs(&acc, &base);
        }
        e >>= 1;
        if e > 0 {
            base = mul_limbs(&base, &base);
        }
    }
    Ok(acc)
}

/// Pure-`std` port of `antt/kernels/proved/wide/src/lib.rs::arith` (all 15 ops + `_ => 0`).
/// Candidate B optimized: zero-copy `&[u64]` slice trimming + word/bit split shifts + pow2 fast-paths.
pub fn arith(op: u8, a: &[u64], b: &[u64]) -> Result<Vec<u64>, WideError> {
    let a = trim_slice(a);
    let b = trim_slice(b);
    match op {
        1 => Ok(add_limbs(a, b)),
        2 => {
            if let Some(k) = exact_pow2(b) {
                shl_bits(a, k)
            } else if let Some(k) = exact_pow2(a) {
                shl_bits(b, k)
            } else {
                Ok(mul_limbs(a, b))
            }
        }
        3 => Ok(sub_saturating(a, b)),
        4 => {
            if b.is_empty() {
                Ok(Vec::new())
            } else if let Some(k) = exact_pow2(b) {
                Ok(shr_bits(a, k))
            } else {
                Ok(div_rem(a, b).0)
            }
        }
        5 => {
            if b.is_empty() {
                Ok(a.to_vec())
            } else if let Some(k) = exact_pow2(b) {
                Ok(mask_low_bits(a, k))
            } else {
                Ok(div_rem(a, b).1)
            }
        }
        6 => Ok(match cmp_limbs(a, b) {
            Ordering::Less => Vec::new(),
            Ordering::Equal => vec![1],
            Ordering::Greater => vec![2],
        }),
        7 => {
            let exp = to_u32_count(b).map_err(|_| WideError::ExponentTooLarge)?;
            pow_limbs(a, exp)
        }
        8 => Ok(if cmp_limbs(a, b) != Ordering::Greater {
            a.to_vec()
        } else {
            b.to_vec()
        }),
        9 => Ok(if cmp_limbs(a, b) != Ordering::Less {
            a.to_vec()
        } else {
            b.to_vec()
        }),
        10 => {
            let n = a.len().min(b.len());
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                out.push(a.get(i).copied().unwrap_or(0) & b.get(i).copied().unwrap_or(0));
            }
            trim_limbs(&mut out);
            Ok(out)
        }
        11 => {
            let n = a.len().max(b.len());
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                out.push(a.get(i).copied().unwrap_or(0) | b.get(i).copied().unwrap_or(0));
            }
            trim_limbs(&mut out);
            Ok(out)
        }
        12 => {
            let n = a.len().max(b.len());
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                out.push(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0));
            }
            trim_limbs(&mut out);
            Ok(out)
        }
        13 => {
            if a.is_empty() {
                return Ok(Vec::new());
            }
            let shift = to_u32_count(b)? as usize;
            shl_bits(a, shift)
        }
        14 => {
            let shift = to_u32_count(b)? as usize;
            Ok(shr_bits(a, shift))
        }
        15 => {
            let bl = bit_len(a);
            if bl <= 1 {
                Ok(Vec::new())
            } else {
                Ok(vec![bl - 1])
            }
        }
        _ => Ok(Vec::new()),
    }
}
