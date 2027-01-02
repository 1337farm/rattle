//! `WP-6 T2` proved-kernel slice `w6_i38`: Batch packed-body integrity verifier.

use crate::w6_i21::KernelError;
use crate::w6_i22::PackedBody;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvedKernelSlice38 { pub index: u32 }
impl ProvedKernelSlice38 { pub const fn new() -> Self { Self { index: 38 } } }
impl Default for ProvedKernelSlice38 { fn default() -> Self { Self::new() } }

pub fn verify_all_packed(bodies: &[PackedBody]) -> Result<usize, KernelError> {
    for b in bodies {
        b.verify_roundtrip()?;
    }
    Ok(bodies.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn batch_packed_verifier_catches_tampering() {
        let ok = PackedBody::pack(b"A", b"B");
        let mut bad = PackedBody::pack(b"C", b"D");
        bad.code[0] ^= 0xff;
        assert_eq!(verify_all_packed(&[ok.clone()]), Ok(1));
        assert_eq!(verify_all_packed(&[ok, bad]), Err(KernelError::PackedTampered));
    }
}
