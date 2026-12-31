//! `WP-5c` slice `w5c_i21`: deterministic native invariant witness and contract facade.

use crate::w5c_i01::{from_u64, nat_add, nat_div_rem, nat_monus, nat_mul, nat_shl_usize, nat_shr_usize};
use crate::w5c_i03::{char_to_nat, decode_char_utf8, encode_char_utf8, nat_to_char};
use crate::w5c_i04::{str_char_at, str_count, str_find, str_len, str_slice};
use crate::w5c_i05::{fnv1a_64, list_append, list_reverse};

/// Immutable slice metadata for `w5c_i21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliceWitness {
    pub slice_id: u16,
    pub parity_tag: u64,
}

/// Compute the deterministic slice witness across Nat, Char, String, and List primitives.
pub fn witness() -> SliceWitness {
    let n = 21_u64;
    let a = from_u64(n.wrapping_mul(257).wrapping_add(13));
    let b = from_u64(n.wrapping_add(3));
    let sum = nat_add(&a, &b);
    let diff = nat_monus(&sum, &b);
    let prod = nat_mul(&diff, &b);
    let (q, r) = nat_div_rem(&prod, &b);
    let shl = nat_shl_usize(&q, (n as usize) % 13);
    let shr = nat_shr_usize(&shl, (n as usize) % 13);
    let ch = nat_to_char(&from_u64(0x41 + (n % 26))).unwrap_or('A');
    let enc = encode_char_utf8(ch);
    let dec = decode_char_utf8(&enc).unwrap_or('\0');
    let cp = char_to_nat(dec);
    let sample = "αβγδε-rant";
    let s_len = str_len(sample) + str_count(sample) + str_find(sample, "rant");
    let c0 = str_char_at(sample, 0) as u32;
    let sl = str_slice(sample, 1, 5);
    let merged = list_reverse(&list_append(&shr, &r));
    let mut buf = Vec::with_capacity(merged.len() + cp.len() + sl.len() + 12);
    buf.extend_from_slice(&merged);
    buf.extend_from_slice(&cp);
    buf.extend_from_slice(sl.as_bytes());
    buf.extend_from_slice(&(s_len as u64).to_le_bytes());
    buf.extend_from_slice(&c0.to_le_bytes());
    SliceWitness {
        slice_id: 21,
        parity_tag: fnv1a_64(&buf),
    }
}
