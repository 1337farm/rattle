//! `WP-6 T2` proved-kernel slice `w6_i27`: Deterministic FNV-1a 64-bit proof digest helper.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice27 { pub index: u32 }
impl ProvedKernelSlice27 { pub const fn new() -> Self { Self { index: 27 } } }
impl Default for ProvedKernelSlice27 { fn default() -> Self { Self::new() } }

/// Compute deterministic 64-bit FNV-1a digest over `(domain, payload)`.
#[must_use]
pub fn proof_digest64(domain: &[u8], payload: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in domain.iter().chain(std::iter::once(&0xff)).chain(payload.iter()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proof_digest_domain_separates() {
        assert_ne!(proof_digest64(b"ty", b"Nat"), proof_digest64(b"tm", b"Nat"));
        assert_eq!(proof_digest64(b"ty", b"Nat"), proof_digest64(b"ty", b"Nat"));
    }
}
