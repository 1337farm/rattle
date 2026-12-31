//! `WP-5a` slice `w5a_i19`: deterministic elaboration and incremental cache witness.

use crate::w5a_i04::{non_crypto_hash, seal_bytes};
use crate::w5a_i05::{canonicalize_stands, verify_strict_unfold_ranks, ReadRecorder};

/// Immutable slice witness for `w5a_i19`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElabSliceWitness {
    pub slice_id: u16,
    pub digest: u64,
    pub ranks_valid: bool,
}

/// Compute the deterministic elaboration witness for slice `w5a_i19`.
pub fn witness() -> ElabSliceWitness {
    let n = 19_u64;
    let mut rec = ReadRecorder::with_capacity(8, 8, 128);
    rec.begin_group();
    rec.record("ModA.DeclB", 2, n.wrapping_mul(31));
    rec.record("ModA.DeclA", 1, n.wrapping_mul(17));
    rec.record("ModA.DeclA", 1, n.wrapping_mul(17));
    let packed = rec.seal_group("ModA");
    let h = non_crypto_hash(packed);
    let seal = seal_bytes(packed);
    let stands = canonicalize_stands(vec![
        ("B".to_string(), "A".to_string()),
        ("A".to_string(), "Root".to_string()),
        ("B".to_string(), "A".to_string()),
    ]);
    let ranks_valid = verify_strict_unfold_ranks(&[n, n + 1, n + 2]) && stands.len() == 2;
    ElabSliceWitness {
        slice_id: 19,
        digest: h.0 ^ u64::from(seal.0[0]),
        ranks_valid,
    }
}
