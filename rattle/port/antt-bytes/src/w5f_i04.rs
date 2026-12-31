#![forbid(unsafe_code)]

use crate::w5f_i01::{BytesMode, DecodeError, Reader};

/// Validated `ATB2` structural node entry (Verifier Invariant 3 & 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireNode {
    Child { back: u32 },
    Term { index: u32 },
    NameRef { idx: u32 },
    LevelRef { idx: u32 },
}

/// Complete structural validation for `straight::File::read` and `wire::skim` (Verifier Invariants 3 & 4):
/// - `1 <= back <= here` for every `Child(back)`
/// - `index < count` for every `Term(index)`
/// - `idx <= seen_names` / `idx <= seen_levels` (never silently accepting out-of-range table indices)
/// - `supposes == false` when `count == 0` (never peeking past the node list).
pub fn validate_wire_frame(
    nodes: &[WireNode],
    seen_names: u32,
    seen_levels: u32,
) -> Result<bool, DecodeError> {
    if nodes.is_empty() {
        return Ok(false);
    }
    let count = nodes.len() as u32;
    for (here_usize, &node) in nodes.iter().enumerate() {
        let here = here_usize as u32;
        match node {
            WireNode::Child { back } => {
                if back == 0 || back > here {
                    return Err(DecodeError::OutOfBounds);
                }
            }
            WireNode::Term { index } => {
                if index >= count {
                    return Err(DecodeError::OutOfBounds);
                }
            }
            WireNode::NameRef { idx } => {
                if idx > seen_names {
                    return Err(DecodeError::OutOfBounds);
                }
            }
            WireNode::LevelRef { idx } => {
                if idx > seen_levels {
                    return Err(DecodeError::OutOfBounds);
                }
            }
        }
    }
    Ok(true)
}

/// Validate `RECTY` / `REC` pair count upfront against `r.left() / 2` (Verifier Invariant 2).
pub fn read_record_field_pairs(r: &mut Reader<'_>, mode: BytesMode) -> Result<Vec<(u64, u64)>, DecodeError> {
    let len = r.checked_count(2, mode)?;
    let mut pairs = Vec::with_capacity(len);
    for _ in 0..len {
        let k = r.uint(mode)?;
        let v = r.uint(mode)?;
        pairs.push((k, v));
    }
    Ok(pairs)
}
