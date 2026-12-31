use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, Builder, Thread};
use std::time::Duration;

use crate::w5b_i06::{SysProbe, default_probe};

pub const LOOK: Duration = Duration::from_millis(10);
pub const A_WHILE: Duration = Duration::from_secs(1);

/// Computes adaptive sleep interval between memory checks, clamped to `[LOOK, A_WHILE]`.
pub fn rest(held: u64, limit: u64) -> Duration {
    let headroom = limit.saturating_sub(held);
    let ms = (headroom / (16 * 1024 * 1024)).clamp(LOOK.as_millis() as u64, A_WHILE.as_millis() as u64);
    Duration::from_millis(ms)
}

/// Parses a KiB value following `key` in a `/proc`-style ASCII table, converting to bytes
/// with overflow-checked arithmetic (returns `None` on overflow or malformed input).
pub fn kib_after(text: &[u8], key: &[u8]) -> Option<u64> {
    if key.is_empty() {
        return None;
    }
    for line in text.split(|&b| b == b'\n') {
        if let Some(rest_line) = line.strip_prefix(key) {
            let mut i = 0usize;
            while let Some(&b) = rest_line.get(i) {
                if b == b' ' || b == b'\t' || b == b':' {
                    i += 1;
                } else {
                    break;
                }
            }
            let start = i;
            let mut val: u64 = 0;
            while let Some(&b) = rest_line.get(i) {
                if b.is_ascii_digit() {
                    let digit = (b - b'0') as u64;
                    val = val.checked_mul(10)?.checked_add(digit)?;
                    i += 1;
                } else {
                    break;
                }
            }
            if i == start {
                return None;
            }
            return val.checked_mul(1024);
        }
    }
    None
}

/// Mutual-exclusion hold preventing OOM watcher intervention during critical sections.
/// Recovers cleanly from poisoned locks via `into_inner()`.
#[derive(Clone, Debug, Default)]
pub struct Hold(Arc<Mutex<()>>);

impl Hold {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(())))
    }

    pub fn during<R>(&self, f: impl FnOnce() -> R) -> R {
        let _guard = match self.0.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        f()
    }
}

pub fn resident() -> Option<u64> {
    default_probe().resident_bytes()
}

pub fn left(limit: u64) -> Option<u64> {
    let used = resident()?;
    Some(limit.saturating_sub(used))
}

#[derive(Debug)]
struct Wake {
    ended: Arc<AtomicBool>,
    watcher: Thread,
}

impl Drop for Wake {
    fn drop(&mut self) {
        self.ended.store(true, Ordering::Release);
        self.watcher.unpark();
    }
}

/// Runs `work` on a dedicated thread while monitoring memory against `limit`.
/// Uses `Wake` drop-guard with Release/Acquire ordering to guarantee zero lost unparks.
pub fn run<T: Send + 'static>(
    thread_builder: Builder,
    limit: u64,
    over: impl FnOnce(u64),
    work: impl FnOnce(Hold) -> T + Send + 'static,
) -> std::io::Result<std::thread::Result<T>> {
    let hold = Hold::new();
    let ended = Arc::new(AtomicBool::new(false));
    let worker_hold = hold.clone();
    let wake = Wake {
        ended: Arc::clone(&ended),
        watcher: thread::current(),
    };

    let handle = thread_builder.spawn(move || {
        let _wake = wake;
        work(worker_hold)
    })?;

    let mut over_fn = Some(over);
    while !ended.load(Ordering::Acquire) {
        let held = resident().unwrap_or(0);
        if limit > 0 && held > limit {
            if let Some(cb) = over_fn.take() {
                hold.during(|| cb(held));
                break;
            }
        }
        thread::park_timeout(rest(held, limit));
    }

    Ok(handle.join())
}
