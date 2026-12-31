use crate::w1_i13::ArenaError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScratchHandle {
    epoch: u64,
    offset: u32,
    len: u32,
}

impl ScratchHandle {
    #[inline]
    pub const fn new(epoch: u64, offset: u32, len: u32) -> Self {
        Self { epoch, offset, len }
    }

    #[inline]
    pub const fn epoch(self) -> u64 {
        self.epoch
    }

    #[inline]
    pub const fn offset(self) -> u32 {
        self.offset
    }

    #[inline]
    pub const fn len(self) -> u32 {
        self.len
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }
}

#[inline]
pub fn validate_handle_epoch(current_epoch: u64, handle: ScratchHandle) -> Result<(), ArenaError> {
    if handle.epoch == 0 || handle.epoch != current_epoch {
        return Err(ArenaError::EpochMismatch {
            expected: current_epoch,
            actual: handle.epoch,
        });
    }
    Ok(())
}
