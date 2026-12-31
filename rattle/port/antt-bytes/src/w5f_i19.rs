#![forbid(unsafe_code)]

use crate::w5f_i01::{BytesMode, DecodeError, Reader};
use crate::w5f_i02::xxh64_oneshot;

/// Port module W5f-I19 verification descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleW5fI19 {
    pub module_index: u32,
}

impl ModuleW5fI19 {
    pub const INDEX: u32 = 19;

    pub fn new() -> Self {
        Self { module_index: 19 }
    }

    pub fn decode_and_hash(&self, bytes: &[u8], mode: BytesMode) -> Result<(u64, u64), DecodeError> {
        let mut r = Reader::new(bytes);
        let v = r.uint(mode)?;
        Ok((v, xxh64_oneshot(bytes, mode)))
    }
}

impl Default for ModuleW5fI19 {
    fn default() -> Self {
        Self::new()
    }
}
