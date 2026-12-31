use crate::w1_i01::MAX_PERSISTENT_ENTRIES;
use crate::w1_i02::{CANARY_BYTES, CANARY_WORD};

pub const CONTRACT_VERSION: &str = "two-arena-v1.0.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractManifest {
    pub version: &'static str,
    pub canary_bytes: usize,
    pub canary_word: u32,
    pub max_persistent_entries: u32,
    pub initial_epoch: u64,
}

pub const fn contract_manifest() -> ContractManifest {
    ContractManifest {
        version: CONTRACT_VERSION,
        canary_bytes: CANARY_BYTES,
        canary_word: CANARY_WORD,
        max_persistent_entries: MAX_PERSISTENT_ENTRIES,
        initial_epoch: 1,
    }
}
