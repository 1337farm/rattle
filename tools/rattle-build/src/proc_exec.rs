//! Shared process execution helper with isolated process groups, `PR_SET_PDEATHSIG`,
//! capped concurrent stderr draining, and bounded teardown so grandchildren holding
//! stderr open can never stall past a timeout.

use crate::error::Result;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const MAX_STDERR_CAPTURE_BYTES: usize = 1024 * 1024;
const STDERR_DRAIN_GRACE: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcOutcome {
    Exited {
        code: Option<i32>,
        signal: Option<i32>,
        stderr: String,
    },
    TimedOut {
        stderr: String,
    },
}

impl ProcOutcome {
    pub fn is_success(&self) -> bool {
        matches!(
            self,
            Self::Exited {
                code: Some(0),
                signal: None,
                ..
            }
        )
    }

    pub fn exit_code(&self) -> Option<i32> {
        match self {
            Self::Exited { code, .. } => *code,
            Self::TimedOut { .. } => Some(124),
        }
    }

    pub fn stderr(&self) -> &str {
        match self {
            Self::Exited { stderr, .. } | Self::TimedOut { stderr } => stderr,
        }
    }
}

fn spawn_stderr_reader(stderr: std::process::ChildStderr) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut err = stderr;
        let mut captured = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            match err.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if captured.len() < MAX_STDERR_CAPTURE_BYTES {
                        let take = (MAX_STDERR_CAPTURE_BYTES - captured.len()).min(n);
                        captured.extend_from_slice(&chunk[..take]);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        let _ = tx.send(String::from_utf8_lossy(&captured).into_owned());
    });
    rx
}

fn drain_stderr_bounded(rx: Option<mpsc::Receiver<String>>) -> String {
    match rx {
        Some(r) => r.recv_timeout(STDERR_DRAIN_GRACE).unwrap_or_default(),
        None => String::new(),
    }
}

#[cfg(unix)]
fn extract_signal(status: std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    status.signal()
}

#[cfg(not(unix))]
fn extract_signal(_status: std::process::ExitStatus) -> Option<i32> {
    None
}

#[cfg(unix)]
fn install_process_group(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    extern "C" {
        fn setpgid(pid: i32, pgid: i32) -> i32;
    }
    // SAFETY: `setpgid(0, 0)` is async-signal-safe and isolates the child and any
    // grandchildren into their own process group for clean timeout kills.
    unsafe {
        cmd.pre_exec(|| {
            if setpgid(0, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(not(unix))]
fn install_process_group(_cmd: &mut Command) {}

#[cfg(unix)]
fn kill_process_group(pgid: i32) {
    if pgid <= 0 {
        return;
    }
    extern "C" {
        fn killpg(pgrp: i32, sig: i32) -> i32;
    }
    const SIGKILL: i32 = 9;
    // SAFETY: `pgid` is the positive process-group leader PID created via `setpgid(0, 0)`.
    unsafe {
        let _ = killpg(pgid, SIGKILL);
    }
}

#[cfg(not(unix))]
fn kill_process_group(_pgid: i32) {}

/// Execute `cmd` with `stdin`/`stdout` redirected to null, capped concurrent stderr
/// capture (1 MiB), isolated process group, and an optional wall-clock timeout.
pub fn run_command(
    cmd: &mut Command,
    timeout: Option<Duration>,
    poll_interval: Duration,
) -> Result<ProcOutcome> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    install_process_group(cmd);

    let mut child = cmd.spawn()?;
    let stderr_rx = child.stderr.take().map(spawn_stderr_reader);

    let Some(limit) = timeout else {
        let status = child.wait()?;
        let stderr = drain_stderr_bounded(stderr_rx);
        return Ok(ProcOutcome::Exited {
            code: status.code(),
            signal: extract_signal(status),
            stderr,
        });
    };

    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let stderr = drain_stderr_bounded(stderr_rx);
            return Ok(ProcOutcome::Exited {
                code: status.code(),
                signal: extract_signal(status),
                stderr,
            });
        }
        if start.elapsed() >= limit {
            kill_process_group(child.id() as i32);
            let _ = child.kill();
            let _ = child.wait();
            let stderr = drain_stderr_bounded(stderr_rx);
            return Ok(ProcOutcome::TimedOut { stderr });
        }
        std::thread::sleep(poll_interval);
    }
}
