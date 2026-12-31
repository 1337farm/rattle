use crate::w2_i04::{MAX_FRAME_LEN, MIN_FRAME_LEN};
use crate::w2_i07::{MAX_TIMEOUT_MS, MIN_TIMEOUT_MS};
use crate::w2_i08::MAX_TRANSIENT_RETRIES;
use crate::w2_i18::PROTOCOL_VERSION;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OracleContractSpec {
    pub protocol_version: u32,
    pub min_frame_len: usize,
    pub max_frame_len: usize,
    pub min_timeout_ms: u64,
    pub max_timeout_ms: u64,
    pub max_transient_retries: usize,
    pub exit_code_count: usize,
}

pub const fn oracle_contract_spec() -> OracleContractSpec {
    OracleContractSpec {
        protocol_version: PROTOCOL_VERSION,
        min_frame_len: MIN_FRAME_LEN,
        max_frame_len: MAX_FRAME_LEN,
        min_timeout_ms: MIN_TIMEOUT_MS,
        max_timeout_ms: MAX_TIMEOUT_MS,
        max_transient_retries: MAX_TRANSIENT_RETRIES,
        exit_code_count: 7,
    }
}
