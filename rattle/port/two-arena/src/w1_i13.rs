use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArenaError {
    EpochOverflow,
    EpochMismatch {
        expected: u64,
        actual: u64,
    },
    CanaryCorrupted {
        offset: usize,
        expected: [u8; 4],
        actual: [u8; 4],
    },
    HandleOutOfBounds {
        offset: u32,
        len: u32,
        used: usize,
    },
    CapacityExceeded {
        requested: usize,
        cap: usize,
    },
    IdSpaceExhausted {
        max: u32,
    },
    UnpublishedId {
        id: u32,
        published: usize,
    },
    MonotonicityViolation {
        previous: usize,
        attempted: usize,
    },
    InvalidAlignment {
        align: usize,
    },
    TableFull,
    Overflow,
    LockPoisoned,
    InvalidConfig,
}

impl fmt::Display for ArenaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EpochOverflow => f.write_str("epoch_overflow"),
            Self::EpochMismatch { expected, actual } => {
                write!(f, "epoch_mismatch(expected={expected},actual={actual})")
            }
            Self::CanaryCorrupted { offset, .. } => {
                write!(f, "canary_corrupted(offset={offset})")
            }
            Self::HandleOutOfBounds { offset, len, used } => {
                write!(f, "handle_oob(offset={offset},len={len},used={used})")
            }
            Self::CapacityExceeded { requested, cap } => {
                write!(f, "capacity_exceeded(requested={requested},cap={cap})")
            }
            Self::IdSpaceExhausted { max } => write!(f, "id_space_exhausted(max={max})"),
            Self::UnpublishedId { id, published } => {
                write!(f, "unpublished_id(id={id},published={published})")
            }
            Self::MonotonicityViolation {
                previous,
                attempted,
            } => write!(
                f,
                "monotonicity_violation(previous={previous},attempted={attempted})"
            ),
            Self::InvalidAlignment { align } => write!(f, "invalid_alignment(align={align})"),
            Self::TableFull => f.write_str("table_full"),
            Self::Overflow => f.write_str("arithmetic_overflow"),
            Self::LockPoisoned => f.write_str("lock_poisoned"),
            Self::InvalidConfig => f.write_str("invalid_config"),
        }
    }
}

impl std::error::Error for ArenaError {}

#[inline]
pub fn checked_add_usize(a: usize, b: usize) -> Result<usize, ArenaError> {
    a.checked_add(b).ok_or(ArenaError::Overflow)
}
