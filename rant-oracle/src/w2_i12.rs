use crate::w2_i04::MAX_FRAME_LEN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DosLimits {
    pub max_frame_bytes: usize,
    pub max_json_depth: usize,
    pub max_concurrent_conns: usize,
}

impl Default for DosLimits {
    fn default() -> Self {
        Self {
            max_frame_bytes: MAX_FRAME_LEN,
            max_json_depth: 4,
            max_concurrent_conns: 16,
        }
    }
}
