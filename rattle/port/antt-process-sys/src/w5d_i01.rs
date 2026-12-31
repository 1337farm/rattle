use std::fmt;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysOutcome {
    Applied,
    Unsupported,
    InvalidInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysError {
    AlreadyConfigured,
    InvalidPid,
}

impl fmt::Display for SysError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyConfigured => f.write_str("oom_exit_already_configured"),
            Self::InvalidPid => f.write_str("invalid_pid"),
        }
    }
}

impl std::error::Error for SysError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OomExitConfig {
    pub code: u8,
    pub message: &'static str,
}

static OOM_CONFIG: OnceLock<OomExitConfig> = OnceLock::new();

/// Pure-`std` process exit (runs atexit handlers; explicit delta vs upstream `libc::_exit`).
pub fn exit_now(code: u8) -> ! {
    std::process::exit(i32::from(code))
}

/// First-call-wins registration; returns `Ok(SysOutcome::Unsupported)` in pure-`std` because
/// async-signal-safe `SIGABRT` handlers require FFI outside `#![forbid(unsafe_code)]`.
pub fn register_oom_exit(cfg: OomExitConfig) -> Result<SysOutcome, SysError> {
    OOM_CONFIG
        .set(cfg)
        .map_err(|_| SysError::AlreadyConfigured)?;
    Ok(SysOutcome::Unsupported)
}

pub fn registered_oom_config() -> Option<OomExitConfig> {
    OOM_CONFIG.get().copied()
}

/// `prctl(PR_SET_THP_DISABLE)` is unavailable in pure-`std`; surfaces honest `Unsupported`.
pub fn no_huge_pages() -> SysOutcome {
    SysOutcome::Unsupported
}

/// `tcgetpgrp`/`getpgrp` is unavailable in pure-`std`; surfaces honest `None`.
pub fn is_a_background_job() -> Option<bool> {
    None
}

/// Rejects `pid == 0` and `pid > i32::MAX as u32` as `Some(false)`.
/// On Linux checks `/proc/<pid>` safely; on macOS returns `None` without FFI.
pub fn pid_alive(pid: u32) -> Option<bool> {
    if pid == 0 || pid > (i32::MAX as u32) {
        return Some(false);
    }
    #[cfg(target_os = "linux")]
    {
        Some(std::path::Path::new("/proc").join(pid.to_string()).exists())
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}
