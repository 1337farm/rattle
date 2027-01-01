//! Canonical little-endian `Nat` arithmetic (`WP-5c`, Verifier Invariant 1 & `WP5C-ABBA-01` winner: -33.98%, 10/10).

use std::cmp::Ordering;

/// Trim trailing zero bytes to enforce canonical LE representation (`0 == []`).
pub fn trim_le(v: &mut Vec<u8>) {
    while v.last() == Some(&0) {
        v.pop();
    }
}

/// Convert canonical LE bytes to `u64` if value fits in 64 bits.
pub fn to_u64_exact(bytes: &[u8]) -> Option<u64> {
    let mut len = bytes.len();
    while len > 0 && bytes[len - 1] == 0 {
        len -= 1;
    }
    if len > 8 {
        return None;
    }
    let mut buf = [0u8; 8];
    buf[..len].copy_from_slice(&bytes[..len]);
    Some(u64::from_le_bytes(buf))
}

/// Convert a `u64` into canonical LE bytes (`0 == []`).
pub fn from_u64(v: u64) -> Vec<u8> {
    if v == 0 {
        return Vec::new();
    }
    let mut out = v.to_le_bytes().to_vec();
    trim_le(&mut out);
    out
}

/// Bit length of a canonical LE `Nat` (`bit_len([]) == 0`).
pub fn bit_len(bytes: &[u8]) -> u64 {
    let mut len = bytes.len();
    while len > 0 && bytes[len - 1] == 0 {
        len -= 1;
    }
    if len == 0 {
        return 0;
    }
    let top = bytes[len - 1];
    ((len - 1) as u64) * 8 + (8 - top.leading_zeros() as u64)
}

/// Compare two canonical LE `Nat` slices.
pub fn nat_cmp(a: &[u8], b: &[u8]) -> Ordering {
    let mut la = a.len();
    while la > 0 && a[la - 1] == 0 {
        la -= 1;
    }
    let mut lb = b.len();
    while lb > 0 && b[lb - 1] == 0 {
        lb -= 1;
    }
    match la.cmp(&lb) {
        Ordering::Equal => {
            for i in (0..la).rev() {
                match a[i].cmp(&b[i]) {
                    Ordering::Equal => {}
                    ord => return ord,
                }
            }
            Ordering::Equal
        }
        ord => ord,
    }
}

/// Addition of two canonical LE `Nat` values.
pub fn nat_add(a: &[u8], b: &[u8]) -> Vec<u8> {
    if let (Some(x), Some(y)) = (to_u64_exact(a), to_u64_exact(b)) {
        let sum = (x as u128) + (y as u128);
        if sum == 0 {
            return Vec::new();
        }
        let mut out = sum.to_le_bytes().to_vec();
        trim_le(&mut out);
        return out;
    }
    let max_len = a.len().max(b.len());
    let mut out = Vec::with_capacity(max_len + 1);
    let mut carry: u16 = 0;
    for i in 0..max_len {
        let xa = *a.get(i).unwrap_or(&0) as u16;
        let yb = *b.get(i).unwrap_or(&0) as u16;
        let s = xa + yb + carry;
        out.push((s & 0xff) as u8);
        carry = s >> 8;
    }
    if carry > 0 {
        out.push(carry as u8);
    }
    trim_le(&mut out);
    out
}

/// Saturating subtraction (`MONUS(x, y) == []` when `x <= y`).
pub fn nat_monus(a: &[u8], b: &[u8]) -> Vec<u8> {
    if nat_cmp(a, b) != Ordering::Greater {
        return Vec::new();
    }
    if let (Some(x), Some(y)) = (to_u64_exact(a), to_u64_exact(b)) {
        return from_u64(x.saturating_sub(y));
    }
    let mut out = Vec::with_capacity(a.len());
    let mut borrow: i16 = 0;
    for i in 0..a.len() {
        let xa = a[i] as i16;
        let yb = *b.get(i).unwrap_or(&0) as i16;
        let mut d = xa - yb - borrow;
        if d < 0 {
            d += 256;
            borrow = 1;
        } else {
            borrow = 0;
        }
        out.push(d as u8);
    }
    trim_le(&mut out);
    out
}

fn to_u64_limbs(bytes: &[u8]) -> Vec<u64> {
    let mut out = Vec::with_capacity((bytes.len() + 7) / 8);
    let full = bytes.len() / 8;
    for i in 0..full {
        let off = i * 8;
        out.push(u64::from_le_bytes([
            bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3],
            bytes[off + 4], bytes[off + 5], bytes[off + 6], bytes[off + 7],
        ]));
    }
    let rem = bytes.len() % 8;
    if rem > 0 {
        let mut buf = [0u8; 8];
        buf[..rem].copy_from_slice(&bytes[full * 8..]);
        out.push(u64::from_le_bytes(buf));
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

fn from_u64_limbs(limbs: &[u64]) -> Vec<u8> {
    let mut len = limbs.len();
    while len > 0 && limbs[len - 1] == 0 {
        len -= 1;
    }
    if len == 0 {
        return Vec::new();
    }
    let top = limbs[len - 1];
    let top_bytes = 8 - (top.leading_zeros() as usize / 8);
    let mut out = Vec::with_capacity((len - 1) * 8 + top_bytes);
    for &w in &limbs[..len - 1] {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out.extend_from_slice(&top.to_le_bytes()[..top_bytes]);
    out
}

/// Multiplication using `Vec<u64>` limbs with `u128` widening (`WP5C-ABBA-01` Candidate B).
pub fn nat_mul(a: &[u8], b: &[u8]) -> Vec<u8> {
    if let (Some(x), Some(y)) = (to_u64_exact(a), to_u64_exact(b)) {
        let p = (x as u128) * (y as u128);
        if p == 0 {
            return Vec::new();
        }
        let mut out = p.to_le_bytes().to_vec();
        trim_le(&mut out);
        return out;
    }
    let la = to_u64_limbs(a);
    let lb = to_u64_limbs(b);
    if la.is_empty() || lb.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; la.len() + lb.len()];
    for (i, &x) in la.iter().enumerate() {
        let mut carry = 0u128;
        let x128 = x as u128;
        for (j, &y) in lb.iter().enumerate() {
            let prod = x128 * (y as u128) + (out[i + j] as u128) + carry;
            out[i + j] = prod as u64;
            carry = prod >> 64;
        }
        out[i + lb.len()] = carry as u64;
    }
    from_u64_limbs(&out)
}

/// Direct pre-sized left shift (`WP5C-ABBA-01` Candidate B).
pub fn nat_shl_usize(a: &[u8], bits: usize) -> Vec<u8> {
    let mut len = a.len();
    while len > 0 && a[len - 1] == 0 {
        len -= 1;
    }
    if len == 0 {
        return Vec::new();
    }
    let a = &a[..len];
    let byte_shift = bits / 8;
    let bit_shift = bits % 8;
    if bit_shift == 0 {
        let mut out = vec![0u8; byte_shift + len];
        out[byte_shift..].copy_from_slice(a);
        return out;
    }
    let inv = 8 - bit_shift;
    let top_carry = a[len - 1] >> inv;
    let extra = usize::from(top_carry != 0);
    let mut out = vec![0u8; byte_shift + len + extra];
    let mut carry = 0u8;
    for (i, &b) in a.iter().enumerate() {
        out[byte_shift + i] = (b << bit_shift) | carry;
        carry = b >> inv;
    }
    if extra == 1 {
        out[byte_shift + len] = carry;
    }
    out
}

/// Direct pre-sized right shift (`WP5C-ABBA-01` Candidate B).
pub fn nat_shr_usize(a: &[u8], bits: usize) -> Vec<u8> {
    let mut len = a.len();
    while len > 0 && a[len - 1] == 0 {
        len -= 1;
    }
    let byte_shift = bits / 8;
    let bit_shift = bits % 8;
    if byte_shift >= len {
        return Vec::new();
    }
    let slice = &a[byte_shift..len];
    if bit_shift == 0 {
        return slice.to_vec();
    }
    let inv = 8 - bit_shift;
    let mut out = vec![0u8; slice.len()];
    for i in 0..slice.len() - 1 {
        out[i] = (slice[i] >> bit_shift) | (slice[i + 1] << inv);
    }
    let last = slice[slice.len() - 1] >> bit_shift;
    if last == 0 {
        out.pop();
    } else {
        out[slice.len() - 1] = last;
    }
    out
}

fn trim_slice(mut bytes: &[u8]) -> &[u8] {
    while bytes.last() == Some(&0) {
        bytes = &bytes[..bytes.len() - 1];
    }
    bytes
}

#[inline]
fn shl1_in_place(r: &mut Vec<u8>, bit: u8) {
    if r.is_empty() {
        if bit == 1 {
            r.push(1);
        }
        return;
    }
    let mut carry = bit;
    for byte in r.iter_mut() {
        let next_carry = *byte >> 7;
        *byte = (*byte << 1) | carry;
        carry = next_carry;
    }
    if carry != 0 {
        r.push(carry);
    }
}

#[inline]
fn sub_in_place(r: &mut Vec<u8>, sub: &[u8]) {
    let mut borrow: i16 = 0;
    for i in 0..r.len() {
        let xa = r[i] as i16;
        let yb = *sub.get(i).unwrap_or(&0) as i16;
        let mut d = xa - yb - borrow;
        if d < 0 {
            d += 256;
            borrow = 1;
        } else {
            borrow = 0;
        }
        r[i] = d as u8;
    }
    trim_le(r);
}

/// Euclidean division & remainder with total zero-divisor semantics (`x / 0 == []`, `x % 0 == x`).
/// Uses zero-allocation in-place shift/subtract loop (`WV1-ABBA-01` winner).
pub fn nat_div_rem(a: &[u8], b: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let canon_a = trim_slice(a);
    let canon_b = trim_slice(b);
    if canon_b.is_empty() {
        return (Vec::new(), canon_a.to_vec());
    }
    if nat_cmp(canon_a, canon_b) == Ordering::Less {
        return (Vec::new(), canon_a.to_vec());
    }
    if let (Some(x), Some(y)) = (to_u64_exact(canon_a), to_u64_exact(canon_b)) {
        return (from_u64(x / y), from_u64(x % y));
    }
    let nbits = bit_len(canon_a) as usize;
    let mut q = vec![0u8; (nbits + 7) / 8];
    let mut r: Vec<u8> = Vec::with_capacity(canon_b.len() + 1);
    for bit_idx in (0..nbits).rev() {
        let bit = (canon_a[bit_idx / 8] >> (bit_idx % 8)) & 1;
        shl1_in_place(&mut r, bit);
        if nat_cmp(&r, canon_b) != Ordering::Less {
            sub_in_place(&mut r, canon_b);
            q[bit_idx / 8] |= 1 << (bit_idx % 8);
        }
    }
    trim_le(&mut q);
    trim_le(&mut r);
    (q, r)
}
