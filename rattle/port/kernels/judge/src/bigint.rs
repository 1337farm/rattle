//! Pure-`std` arbitrary-precision unsigned integer (`BigUint`), replacing
//! `num-bigint` for `kernels/judge` native `nat` operations with zero external deps.

use core::cmp::Ordering;

pub const MAX_BIGUINT_LIMBS: usize = 1024;
pub const MAX_DEC_DIGITS: usize = 10_000;
pub const MAX_POW_EXP: u32 = 4096;

/// Little-endian base-`2^32` unsigned integer with canonical trimmed limbs
/// (zero is represented as an empty `Vec`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BigUint {
    limbs: Vec<u32>,
}

impl BigUint {
    pub const ZERO: Self = Self { limbs: Vec::new() };

    pub fn from_u64(v: u64) -> Self {
        let lo = v as u32;
        let hi = (v >> 32) as u32;
        let mut limbs = Vec::new();
        if hi != 0 {
            limbs.push(lo);
            limbs.push(hi);
        } else if lo != 0 {
            limbs.push(lo);
        }
        Self { limbs }
    }

    pub fn from_le_bytes(bytes: &[u8]) -> Self {
        let mut limbs = Vec::with_capacity((bytes.len() + 3) / 4);
        let mut i = 0;
        while i < bytes.len() {
            let mut w = [0u8; 4];
            let end = (i + 4).min(bytes.len());
            w[..end - i].copy_from_slice(&bytes[i..end]);
            limbs.push(u32::from_le_bytes(w));
            i += 4;
        }
        let mut out = Self { limbs };
        out.trim();
        out
    }

    pub fn to_le_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.limbs.len() * 4);
        for &l in &self.limbs {
            out.extend_from_slice(&l.to_le_bytes());
        }
        while out.last() == Some(&0) {
            out.pop();
        }
        out
    }

    pub fn from_dec_str(s: &str) -> Option<Self> {
        if s.is_empty() || s.len() > MAX_DEC_DIGITS {
            return None;
        }
        let mut acc = Self::ZERO;
        for b in s.bytes() {
            if !b.is_ascii_digit() {
                return None;
            }
            acc = acc.mul_u32(10).add_u32((b - b'0') as u32);
        }
        Some(acc)
    }

    pub fn to_dec_str(&self) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let mut cur = self.clone();
        let ten = Self::from_u64(10);
        let mut digits = Vec::new();
        while !cur.is_zero() {
            let (q, r) = cur.div_rem(&ten).unwrap_or((Self::ZERO, Self::ZERO));
            let d = r.limbs.first().copied().unwrap_or(0) as u8;
            digits.push(b'0' + d);
            cur = q;
        }
        digits.reverse();
        String::from_utf8(digits).unwrap_or_else(|_| "0".to_string())
    }

    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    fn trim(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    pub fn cmp_val(&self, other: &Self) -> Ordering {
        if self.limbs.len() != other.limbs.len() {
            return self.limbs.len().cmp(&other.limbs.len());
        }
        for (&a, &b) in self.limbs.iter().rev().zip(other.limbs.iter().rev()) {
            if a != b {
                return a.cmp(&b);
            }
        }
        Ordering::Equal
    }

    pub fn add_u32(&self, rhs: u32) -> Self {
        if rhs == 0 {
            return self.clone();
        }
        let mut out = self.limbs.clone();
        let mut carry = rhs as u64;
        for l in &mut out {
            let sum = (*l as u64) + carry;
            *l = sum as u32;
            carry = sum >> 32;
            if carry == 0 {
                break;
            }
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        let mut res = Self { limbs: out };
        res.trim();
        res
    }

    pub fn mul_u32(&self, rhs: u32) -> Self {
        if rhs == 0 || self.is_zero() {
            return Self::ZERO;
        }
        let mut out = Vec::with_capacity(self.limbs.len() + 1);
        let mut carry = 0u64;
        for &l in &self.limbs {
            let prod = (l as u64) * (rhs as u64) + carry;
            out.push(prod as u32);
            carry = prod >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        let mut res = Self { limbs: out };
        res.trim();
        res
    }

    pub fn add(&self, other: &Self) -> Self {
        let max_len = self.limbs.len().max(other.limbs.len());
        let mut out = Vec::with_capacity(max_len + 1);
        let mut carry = 0u64;
        for i in 0..max_len {
            let a = self.limbs.get(i).copied().unwrap_or(0) as u64;
            let b = other.limbs.get(i).copied().unwrap_or(0) as u64;
            let sum = a + b + carry;
            out.push(sum as u32);
            carry = sum >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        let mut res = Self { limbs: out };
        res.trim();
        res
    }

    pub fn sub_checked(&self, other: &Self) -> Option<Self> {
        if self.cmp_val(other) == Ordering::Less {
            return None;
        }
        let mut out = Vec::with_capacity(self.limbs.len());
        let mut borrow = 0i64;
        for i in 0..self.limbs.len() {
            let a = self.limbs[i] as i64;
            let b = other.limbs.get(i).copied().unwrap_or(0) as i64;
            let mut diff = a - b - borrow;
            if diff < 0 {
                diff += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            out.push(diff as u32);
        }
        let mut res = Self { limbs: out };
        res.trim();
        Some(res)
    }

    pub fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::ZERO;
        }
        let mut out = vec![0u32; self.limbs.len() + other.limbs.len()];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &b) in other.limbs.iter().enumerate() {
                let prod = (a as u64) * (b as u64) + (out[i + j] as u64) + carry;
                out[i + j] = prod as u32;
                carry = prod >> 32;
            }
            out[i + other.limbs.len()] = carry as u32;
        }
        let mut res = Self { limbs: out };
        res.trim();
        res
    }

    fn shl1(&mut self) {
        let mut carry = 0u32;
        for l in &mut self.limbs {
            let next_carry = *l >> 31;
            *l = (*l << 1) | carry;
            carry = next_carry;
        }
        if carry != 0 {
            self.limbs.push(carry);
        }
    }

    fn bit_len(&self) -> usize {
        if let Some(&top) = self.limbs.last() {
            (self.limbs.len() - 1) * 32 + (32 - top.leading_zeros() as usize)
        } else {
            0
        }
    }

    fn get_bit(&self, idx: usize) -> bool {
        let limb = idx / 32;
        let bit = idx % 32;
        self.limbs
            .get(limb)
            .map(|&v| ((v >> bit) & 1) != 0)
            .unwrap_or(false)
    }

    fn set_bit(&mut self, idx: usize) {
        let limb = idx / 32;
        let bit = idx % 32;
        if self.limbs.len() <= limb {
            self.limbs.resize(limb + 1, 0);
        }
        self.limbs[limb] |= 1u32 << bit;
    }

    /// Returns `(quotient, remainder)` or `None` on division by zero.
    pub fn div_rem(&self, divisor: &Self) -> Option<(Self, Self)> {
        if divisor.is_zero() {
            return None;
        }
        if self.cmp_val(divisor) == Ordering::Less {
            return Some((Self::ZERO, self.clone()));
        }
        let mut q = Self::ZERO;
        let mut r = Self::ZERO;
        for i in (0..self.bit_len()).rev() {
            r.shl1();
            if self.get_bit(i) {
                r.set_bit(0);
            }
            if r.cmp_val(divisor) != Ordering::Less {
                r = r.sub_checked(divisor).unwrap_or(Self::ZERO);
                q.set_bit(i);
            }
        }
        q.trim();
        r.trim();
        Some((q, r))
    }

    pub fn pow_u32(&self, mut exp: u32) -> Self {
        let mut base = self.clone();
        let mut acc = Self::from_u64(1);
        while exp > 0 {
            if exp & 1 == 1 {
                acc = acc.mul(&base);
            }
            exp >>= 1;
            if exp > 0 {
                base = base.mul(&base);
            }
        }
        acc
    }

    pub fn checked_pow_u32(&self, mut exp: u32) -> Option<Self> {
        if exp > MAX_POW_EXP {
            return None;
        }
        let mut base = self.clone();
        let mut acc = Self::from_u64(1);
        while exp > 0 {
            if exp & 1 == 1 {
                if acc.limbs.len().saturating_add(base.limbs.len()) > MAX_BIGUINT_LIMBS {
                    return None;
                }
                acc = acc.mul(&base);
            }
            exp >>= 1;
            if exp > 0 {
                if base.limbs.len().saturating_mul(2) > MAX_BIGUINT_LIMBS {
                    return None;
                }
                base = base.mul(&base);
            }
        }
        Some(acc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_and_decimal_roundtrip() {
        let a = BigUint::from_dec_str("123456789012345678901234567890").unwrap();
        let b = BigUint::from_dec_str("98765432109876543210").unwrap();
        let sum = a.add(&b);
        assert_eq!(sum.to_dec_str(), "123456789111111111011111111100");
        assert_eq!(sum.sub_checked(&b), Some(a.clone()));
        assert_eq!(b.sub_checked(&a), None);

        let prod = a.mul(&b);
        let (q, r) = prod.div_rem(&b).unwrap();
        assert_eq!(q, a);
        assert!(r.is_zero());

        assert_eq!(a.div_rem(&BigUint::ZERO), None);
        let p = BigUint::from_u64(2).pow_u32(128);
        assert_eq!(p.to_dec_str(), "340282366920938463463374607431768211456");
        assert_eq!(BigUint::from_le_bytes(&p.to_le_bytes()), p);
    }

    #[test]
    fn zero_and_invalid_inputs() {
        assert!(BigUint::ZERO.is_zero());
        assert_eq!(BigUint::ZERO.to_dec_str(), "0");
        assert_eq!(BigUint::from_dec_str(""), None);
        assert_eq!(BigUint::from_dec_str("12a"), None);
        let too_long = "9".repeat(MAX_DEC_DIGITS + 1);
        assert_eq!(BigUint::from_dec_str(&too_long), None);
        assert_eq!(BigUint::from_u64(2).checked_pow_u32(MAX_POW_EXP + 1), None);
        assert!(BigUint::from_u64(2).checked_pow_u32(128).is_some());
    }
}
