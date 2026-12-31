use std::sync::Arc;

use crate::w1_i03::{ScratchHandle, validate_handle_epoch};
use crate::w1_i04::{TrapEvent, TrapHook, TrapKind};
use crate::w1_i13::{ArenaError, checked_add_usize};

pub const CANARY_WORD: u32 = 0xDEAD_BEEF;
pub const CANARY_WORD_BYTES: [u8; 4] = CANARY_WORD.to_le_bytes();
pub const CANARY_BYTES: usize = 64;

#[derive(Debug)]
pub struct ObligationScratchArena {
    buf: Vec<u8>,
    data_cap: usize,
    used: usize,
    epoch: u64,
    poisoned: bool,
    trap_hook: Option<TrapHook>,
}

impl ObligationScratchArena {
    pub fn with_capacity(data_cap: usize) -> Result<Self, ArenaError> {
        let total = checked_add_usize(CANARY_BYTES, data_cap)?;
        let total = checked_add_usize(total, CANARY_BYTES)?;
        let mut buf = vec![0u8; total];
        Self::write_canary_slice(&mut buf, 0)?;
        Self::write_canary_slice(&mut buf, checked_add_usize(CANARY_BYTES, data_cap)?)?;
        Ok(Self {
            buf,
            data_cap,
            used: 0,
            epoch: 1,
            poisoned: false,
            trap_hook: None,
        })
    }

    fn write_canary_slice(buf: &mut [u8], start: usize) -> Result<(), ArenaError> {
        let end = checked_add_usize(start, CANARY_BYTES)?;
        let region = buf.get_mut(start..end).ok_or(ArenaError::Overflow)?;
        for chunk in region.chunks_exact_mut(4) {
            chunk.copy_from_slice(&CANARY_WORD_BYTES);
        }
        Ok(())
    }

    pub fn set_trap_hook(&mut self, hook: Arc<dyn Fn(&TrapEvent) + Send + Sync>) {
        self.trap_hook = Some(TrapHook::new(hook));
    }

    pub fn clear_trap_hook(&mut self) {
        self.trap_hook = None;
    }

    pub(crate) fn fire_trap(&self, event: TrapEvent) {
        if let Some(hook) = &self.trap_hook {
            hook.trigger(&event);
        }
    }

    #[inline]
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    #[inline]
    pub fn used(&self) -> usize {
        self.used
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.data_cap
    }

    #[inline]
    pub fn is_poisoned(&self) -> bool {
        self.poisoned
    }

    pub fn verify_canaries(&self) -> Result<(), ArenaError> {
        self.check_canary_at(0)?;
        let tail_start = checked_add_usize(CANARY_BYTES, self.data_cap)?;
        self.check_canary_at(tail_start)?;
        Ok(())
    }

    fn check_canary_at(&self, start: usize) -> Result<(), ArenaError> {
        let end = checked_add_usize(start, CANARY_BYTES)?;
        let region = self.buf.get(start..end).ok_or(ArenaError::Overflow)?;
        for (i, chunk) in region.chunks_exact(4).enumerate() {
            if chunk != CANARY_WORD_BYTES {
                let mut actual = [0u8; 4];
                actual.copy_from_slice(chunk);
                let byte_offset = start.saturating_add(i.saturating_mul(4));
                self.fire_trap(TrapEvent {
                    kind: TrapKind::CanaryCorrupted,
                    epoch: self.epoch,
                    expected_epoch: self.epoch,
                    offset: byte_offset,
                    detail: "canary_corrupted",
                });
                return Err(ArenaError::CanaryCorrupted {
                    offset: byte_offset,
                    expected: CANARY_WORD_BYTES,
                    actual,
                });
            }
        }
        Ok(())
    }

    pub fn alloc(&mut self, bytes: &[u8]) -> Result<ScratchHandle, ArenaError> {
        self.alloc_aligned(bytes, 1)
    }

    pub fn alloc_aligned(&mut self, bytes: &[u8], align: usize) -> Result<ScratchHandle, ArenaError> {
        if self.poisoned {
            return Err(ArenaError::EpochOverflow);
        }
        if align == 0 || !align.is_power_of_two() {
            return Err(ArenaError::InvalidAlignment { align });
        }
        self.verify_canaries()?;

        let mask = align.wrapping_sub(1);
        let aligned = checked_add_usize(self.used, mask)? & !mask;
        let end = checked_add_usize(aligned, bytes.len())?;
        if end > self.data_cap {
            return Err(ArenaError::CapacityExceeded {
                requested: end,
                cap: self.data_cap,
            });
        }

        let buf_start = checked_add_usize(CANARY_BYTES, aligned)?;
        let buf_end = checked_add_usize(buf_start, bytes.len())?;
        let dst = self
            .buf
            .get_mut(buf_start..buf_end)
            .ok_or(ArenaError::Overflow)?;
        dst.copy_from_slice(bytes);
        self.used = end;

        let offset_u32 = u32::try_from(aligned).map_err(|_| ArenaError::Overflow)?;
        let len_u32 = u32::try_from(bytes.len()).map_err(|_| ArenaError::Overflow)?;
        Ok(ScratchHandle::new(self.epoch, offset_u32, len_u32))
    }

    pub fn resolve(&self, handle: ScratchHandle) -> Result<&[u8], ArenaError> {
        if self.poisoned {
            return Err(ArenaError::EpochOverflow);
        }
        if let Err(err) = validate_handle_epoch(self.epoch, handle) {
            self.fire_trap(TrapEvent {
                kind: TrapKind::EpochMismatch,
                epoch: handle.epoch(),
                expected_epoch: self.epoch,
                offset: handle.offset() as usize,
                detail: "cross_epoch_handle",
            });
            return Err(err);
        }
        self.verify_canaries()?;

        let start = handle.offset() as usize;
        let len = handle.len() as usize;
        let end = checked_add_usize(start, len)?;
        if end > self.used {
            self.fire_trap(TrapEvent {
                kind: TrapKind::OutOfBounds,
                epoch: handle.epoch(),
                expected_epoch: self.epoch,
                offset: start,
                detail: "handle_out_of_bounds",
            });
            return Err(ArenaError::HandleOutOfBounds {
                offset: handle.offset(),
                len: handle.len(),
                used: self.used,
            });
        }

        let buf_start = checked_add_usize(CANARY_BYTES, start)?;
        let buf_end = checked_add_usize(buf_start, len)?;
        self.buf
            .get(buf_start..buf_end)
            .ok_or(ArenaError::HandleOutOfBounds {
                offset: handle.offset(),
                len: handle.len(),
                used: self.used,
            })
    }

    pub fn reset(&mut self) -> Result<u64, ArenaError> {
        self.verify_canaries()?;
        match self.epoch.checked_add(1) {
            Some(next) => {
                self.epoch = next;
                self.used = 0;
                Ok(next)
            }
            None => {
                self.poisoned = true;
                self.fire_trap(TrapEvent {
                    kind: TrapKind::EpochOverflow,
                    epoch: self.epoch,
                    expected_epoch: self.epoch,
                    offset: 0,
                    detail: "u64_epoch_overflow",
                });
                Err(ArenaError::EpochOverflow)
            }
        }
    }

    pub(crate) fn set_epoch_internal(&mut self, epoch: u64) {
        self.epoch = epoch;
        self.poisoned = false;
    }

    pub(crate) fn corrupt_canary_internal(&mut self, tail: bool, rel_offset: usize, byte: u8) -> Result<(), ArenaError> {
        if rel_offset >= CANARY_BYTES {
            return Err(ArenaError::Overflow);
        }
        let base = if tail {
            checked_add_usize(CANARY_BYTES, self.data_cap)?
        } else {
            0
        };
        let idx = checked_add_usize(base, rel_offset)?;
        let slot = self.buf.get_mut(idx).ok_or(ArenaError::Overflow)?;
        *slot = byte;
        Ok(())
    }
}
