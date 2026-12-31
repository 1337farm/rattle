//! Build-identity binding and non-cryptographic digest separation (`WP-5a`, Verifier Invariant 4).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Artifact wire format tag and schema version.
pub const FORMAT: &str = "ATR4";
pub const VERSION: u32 = 4;
pub const SOURCE_STAMP: &str = "rattle-antt-elab-0.1.0";

static UNIDENTIFIED_SEQ: AtomicU64 = AtomicU64::new(1);

/// Non-cryptographic table hash (distinct type from `SealDigest`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FxHash64(pub u64);

/// Content seal digest (distinct type from `FxHash64` to prevent accidental mixing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SealDigest(pub [u8; 32]);

/// Build identity bound into every cache header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildIdentity {
    pub format: &'static str,
    pub version: u32,
    pub source_stamp: &'static str,
    pub build_id: String,
}

impl BuildIdentity {
    /// Construct a build identity from an optional binary build ID.
    /// Falls back to a unique `unidentified-<pid>-<nanos>-<seq>` string so two runs never collide.
    pub fn from_optional_id(binary_build_id: Option<&str>) -> Self {
        let build_id = match binary_build_id {
            Some(id) if !id.is_empty() => id.to_string(),
            _ => {
                let pid = std::process::id();
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let seq = UNIDENTIFIED_SEQ.fetch_add(1, Ordering::Relaxed);
                format!("unidentified-{pid}-{nanos}-{seq}")
            }
        };
        Self {
            format: FORMAT,
            version: VERSION,
            source_stamp: SOURCE_STAMP,
            build_id,
        }
    }
}

/// Compute a non-cryptographic FNV-1a-64 hash (`FxHash64`).
pub fn non_crypto_hash(bytes: &[u8]) -> FxHash64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    FxHash64(h)
}

/// Compute a deterministic 32-byte seal digest (distinct type from `FxHash64`).
pub fn seal_bytes(bytes: &[u8]) -> SealDigest {
    let mut out = [0u8; 32];
    for lane in 0..4usize {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325_u64.wrapping_add((lane as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        out[lane * 8..(lane + 1) * 8].copy_from_slice(&h.to_le_bytes());
    }
    SealDigest(out)
}
