use std::fmt;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrapKind {
    EpochMismatch,
    EpochOverflow,
    CanaryCorrupted,
    OutOfBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrapEvent {
    pub kind: TrapKind,
    pub epoch: u64,
    pub expected_epoch: u64,
    pub offset: usize,
    pub detail: &'static str,
}

#[derive(Clone)]
pub struct TrapHook {
    callback: Arc<dyn Fn(&TrapEvent) + Send + Sync>,
}

impl TrapHook {
    pub fn new(callback: Arc<dyn Fn(&TrapEvent) + Send + Sync>) -> Self {
        Self { callback }
    }

    pub fn trigger(&self, event: &TrapEvent) {
        (self.callback)(event);
    }
}

impl fmt::Debug for TrapHook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TrapHook(<callback>)")
    }
}
