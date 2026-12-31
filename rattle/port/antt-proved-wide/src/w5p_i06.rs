use std::cmp::Ordering;

use crate::w5p_i01::{
    WideError, add_limbs, bit_len, cmp_limbs, mul_limbs, sub_saturating, trim_limbs, trim_slice,
};

const MAX_SHIFT_BITS: usize = 1 << 24;

/// Word/bit split left shift with explicit `bit_shift == 0` guard (zero shift-overflow panic).
pub fn shl_bits(a: &[u64], shift: usize) -> Result<Vec<u64>, WideError> {
    let a = trim_slice(a);
    if a.is_empty() || shift == 0 {
        return Ok(a.to_vec());
    }
    if shift > MAX_SHIFT_BITS {
        return Err(WideError::ShiftTooLarge);
    }
    let word_shift = shift / 64;
    let bit_shift = shift % 64;
    let out_len = a
        .len()
        .checked_add(word_shift)
        .and_then(|v| v.checked_add(usize::from(bit_shift != 0)))
        .ok_or(WideError::ShiftTooLarge)?;
    let mut out = vec![0u64; out_len];
    if bit_shift == 0 {
        if let Some(dst) = out.get_mut(word_shift..word_shift + a.len()) {
            dst.copy_from_slice(a);
        }
    } else {
        let rev = 64 - bit_shift;
        let mut carry = 0u64;
        for (i, &w) in a.iter().enumerate() {
            if let Some(slot) = out.get_mut(word_shift + i) {
                *slot = (w << bit_shift) | carry;
            }
            carry = w >> rev;
        }
        if carry != 0 {
            if let Some(slot) = out.get_mut(word_shift + a.len()) {
                *slot = carry;
            }
        }
    }
    trim_limbs(&mut out);
    Ok(out)
}

/// Word/bit split right shift with explicit `bit_shift == 0` guard.
pub fn shr_bits(a: &[u64], shift: usize) -> Vec<u64> {
    let a = trim_slice(a);
    if a.is_empty() || shift == 0 {
        return a.to_vec();
    }
    let word_shift = shift / 64;
    if word_shift >= a.len() {
        return Vec::new();
    }
    let bit_shift = shift % 64;
    let rem_len = a.len() - word_shift;
    let mut out = Vec::with_capacity(rem_len);
    if bit_shift == 0 {
        if let Some(src) = a.get(word_shift..) {
            out.extend_from_slice(src);
        }
    } else {
        let rev = 64 - bit_shift;
        for i in 0..rem_len {
            let cur = a.get(word_shift + i).copied().unwrap_or(0);
            let next = a.get(word_shift + i + 1).copied().unwrap_or(0);
            out.push((cur >> bit_shift) | (next << rev));
        }
    }
    trim_limbs(&mut out);
    out
}

/// Keeps the lowest `bits` bits of `a` (exact `a % 2^bits`).
pub fn mask_low_bits(a: &[u64], bits: usize) -> Vec<u64> {
    let a = trim_slice(a);
    if a.is_empty() || bits == 0 {
        return Vec::new();
    }
    let full_words = bits / 64;
    let rem_bits = bits % 64;
    let take = a.len().min(full_words + usize::from(rem_bits != 0));
    let mut out = a.get(..take).unwrap_or(&[]).to_vec();
    if rem_bits != 0 && out.len() > full_words {
        if let Some(last) = out.get_mut(full_words) {
            *last &= (1u64 << rem_bits) - 1;
        }
    }
    trim_limbs(&mut out);
    out
}

/// Pure-`std` binary long division returning `(quotient, remainder)` with canonical limbs.
pub fn div_rem(a: &[u64], b: &[u64]) -> (Vec<u64>, Vec<u64>) {
    let a = trim_slice(a);
    let b = trim_slice(b);
    if b.is_empty() {
        return (Vec::new(), a.to_vec());
    }
    match cmp_limbs(a, b) {
        Ordering::Less => return (Vec::new(), a.to_vec()),
        Ordering::Equal => return (vec![1], Vec::new()),
        Ordering::Greater => {}
    }
    let a_bits = bit_len(a) as usize;
    let mut q = vec![0u64; a.len()];
    let mut r: Vec<u64> = Vec::with_capacity(b.len() + 1);
    for bit_idx in (0..a_bits).rev() {
        // r = (r << 1) | bit(a, bit_idx)
        let mut carry = ((a.get(bit_idx / 64).copied().unwrap_or(0) >> (bit_idx % 64)) & 1) as u64;
        for w in &mut r {
            let next_carry = *w >> 63;
            *w = (*w << 1) | carry;
            carry = next_carry;
        }
        if carry != 0 {
            r.push(carry);
        }
        if cmp_limbs(&r, b) != Ordering::Less {
            r = sub_saturating(&r, b);
            if let Some(slot) = q.get_mut(bit_idx / 64) {
                *slot |= 1u64 << (bit_idx % 64);
            }
        }
    }
    trim_limbs(&mut q);
    trim_limbs(&mut r);
    (q, r)
}

/// Candidate A (Baseline) for ABBA comparison: allocates normalized copies on every call
/// and executes generic bit-by-bit shifts without pow2 fast-paths.
pub fn arith_baseline(op: u8, a: &[u64], b: &[u64]) -> Result<Vec<u64>, WideError> {
    let mut av = a.to_vec();
    let mut bv = b.to_vec();
    trim_limbs(&mut av);
    trim_limbs(&mut bv);
    match op {
        1 => Ok(add_limbs(&av, &bv)),
        2 => Ok(mul_limbs(&av, &bv)),
        3 => Ok(sub_saturating(&av, &bv)),
        4 => Ok(div_rem(&av, &bv).0),
        5 => Ok(div_rem(&av, &bv).1),
        13 => {
            if av.is_empty() {
                return Ok(Vec::new());
            }
            let shift = match bv.as_slice() {
                [] => 0usize,
                [v] => u32::try_from(*v).map_err(|_| WideError::ShiftTooLarge)? as usize,
                _ => return Err(WideError::ShiftTooLarge),
            };
            let mut cur = av;
            for _ in 0..shift {
                let mut carry = 0u64;
                for w in &mut cur {
                    let next = *w >> 63;
                    *w = (*w << 1) | carry;
                    carry = next;
                }
                if carry != 0 {
                    cur.push(carry);
                }
            }
            trim_limbs(&mut cur);
            Ok(cur)
        }
        14 => {
            let shift = match bv.as_slice() {
                [] => 0usize,
                [v] => u32::try_from(*v).map_err(|_| WideError::ShiftTooLarge)? as usize,
                _ => return Err(WideError::ShiftTooLarge),
            };
            let mut cur = av;
            for _ in 0..shift {
                let mut carry = 0u64;
                for w in cur.iter_mut().rev() {
                    let next = *w & 1;
                    *w = (*w >> 1) | (carry << 63);
                    carry = next;
                }
                trim_limbs(&mut cur);
                if cur.is_empty() {
                    break;
                }
            }
            Ok(cur)
        }
        _ => crate::w5p_i01::arith(op, &av, &bv),
    }
}
