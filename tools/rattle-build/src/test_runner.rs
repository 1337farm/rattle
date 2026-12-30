//! Pure-Rust parity with `rattle/bazel/run_tests.sh` exit-code protocol.

use crate::error::{Error, Result};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const EXIT_OK: i32 = 50;
pub const EXIT_ERR: i32 = 51;
pub const EXIT_NO_SUCH_TEST: i32 = 52;
pub const EXIT_TIMEOUT: i32 = 124;
pub const EXIT_PANIC: i32 = 132;
pub const EXIT_STACK_OVERFLOW: i32 = 133;

const MAX_STDERR_CAPTURE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestEntry {
    pub id: String,
    pub name: String,
    pub expected: String,
    pub expected_hex_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestOutcome {
    Passed { used_io_harness: bool },
    Ignored,
    Failed { exit_code: i32, reason: String },
}

/// Parse `rattle test-list` output lines: `<id> <name> <expected> <text>`.
pub fn parse_test_list(stdout: &str) -> Result<Vec<TestEntry>> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let parts: Vec<&str> = t.split_whitespace().collect();
        if parts.len() < 2 {
            return Err(Error::Config(format!("malformed `test-list` line: `{t}`")));
        }
        out.push(TestEntry {
            id: parts[0].to_string(),
            name: parts[1].to_string(),
            expected: parts.get(2).copied().unwrap_or("").to_string(),
            expected_hex_text: parts.get(3).copied().unwrap_or("").to_string(),
        });
    }
    Ok(out)
}

/// Evaluate a test exit status against `run_tests.sh` semantics.
pub fn evaluate_exit_status(entry: &TestEntry, code: i32, stderr: &str) -> Result<bool> {
    match code {
        EXIT_OK => Ok(entry.expected.is_empty()),
        EXIT_ERR => Ok(false),
        EXIT_TIMEOUT | EXIT_STACK_OVERFLOW => Ok(false),
        EXIT_PANIC => {
            if entry.expected != "panics" {
                return Ok(false);
            }
            if entry.expected_hex_text.is_empty() {
                return Ok(true);
            }
            let expected_msg = decode_hex_utf8(&entry.expected_hex_text)?;
            Ok(extract_panic_message(stderr).contains(&expected_msg))
        }
        _ => Ok(false),
    }
}

fn extract_panic_message(stderr: &str) -> &str {
    if let Some(idx) = stderr.rfind("panicked: ") {
        return &stderr[idx + "panicked: ".len()..];
    }
    if let Some(idx) = stderr.rfind("panicked at ") {
        if let Some(nl) = stderr[idx..].find(":\n") {
            return &stderr[idx + nl + 2..];
        }
    }
    stderr
}

pub fn decode_hex_utf8(hex: &str) -> Result<String> {
    let raw = hex.as_bytes();
    if !raw.len().is_multiple_of(2) {
        return Err(Error::Config(format!("odd-length panic hex `{hex}`")));
    }
    let mut bytes = Vec::with_capacity(raw.len() / 2);
    for pair in raw.chunks_exact(2) {
        if !pair[0].is_ascii_hexdigit() || !pair[1].is_ascii_hexdigit() {
            return Err(Error::Config(format!("invalid panic hex `{hex}`")));
        }
        let s = std::str::from_utf8(pair)
            .map_err(|_| Error::Config(format!("invalid panic hex `{hex}`")))?;
        let b = u8::from_str_radix(s, 16)
            .map_err(|_| Error::Config(format!("invalid panic hex `{hex}`")))?;
        bytes.push(b);
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Run one test case with stdin `/dev/null`, `TEST_TMPDIR`, per-test timeout,
/// and lazy `io_harness` retry strictly on exit code `52` (`NO_SUCH_TEST`).
pub fn run_single_test(
    entry: &TestEntry,
    plain_harness: &Path,
    io_harness: Option<&Path>,
    test_tmpdir: &Path,
    timeout: Duration,
) -> Result<TestOutcome> {
    if entry.expected == "ignored" {
        return Ok(TestOutcome::Ignored);
    }
    std::fs::create_dir_all(test_tmpdir)?;

    let (code, stderr) = exec_harness(plain_harness, &entry.id, test_tmpdir, timeout)?;
    if code == EXIT_NO_SUCH_TEST {
        if let Some(io_bin) = io_harness {
            let (io_code, io_stderr) = exec_harness(io_bin, &entry.id, test_tmpdir, timeout)?;
            return Ok(if evaluate_exit_status(entry, io_code, &io_stderr)? {
                TestOutcome::Passed {
                    used_io_harness: true,
                }
            } else {
                TestOutcome::Failed {
                    exit_code: io_code,
                    reason: format_failure_reason(io_code, entry),
                }
            });
        }
    }
    Ok(if evaluate_exit_status(entry, code, &stderr)? {
        TestOutcome::Passed {
            used_io_harness: false,
        }
    } else {
        TestOutcome::Failed {
            exit_code: code,
            reason: format_failure_reason(code, entry),
        }
    })
}

fn format_failure_reason(code: i32, entry: &TestEntry) -> String {
    match code {
        EXIT_OK => "didn't panic".to_string(),
        EXIT_ERR => "returned an error".to_string(),
        EXIT_NO_SUCH_TEST => format!("harness lacks test `{}`", entry.name),
        EXIT_TIMEOUT => "timed out".to_string(),
        EXIT_PANIC => "panicked (unexpected or message mismatch)".to_string(),
        EXIT_STACK_OVERFLOW => "ran out of stack/table space".to_string(),
        other => format!("unexpected exit code {other}"),
    }
}

fn exit_status_code(status: std::process::ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return 128 + sig;
        }
    }
    EXIT_ERR
}

fn exec_harness(
    bin: &Path,
    test_id: &str,
    test_tmpdir: &Path,
    timeout: Duration,
) -> Result<(i32, String)> {
    let mut cmd = Command::new(bin);
    cmd.arg(test_id)
        .env("TEST_TMPDIR", test_tmpdir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        extern "C" {
            fn setpgid(pid: i32, pgid: i32) -> i32;
        }
        // SAFETY: `setpgid(0, 0)` is async-signal-safe and isolates the test harness
        // and any grandchildren into their own process group for clean timeout kills.
        unsafe {
            cmd.pre_exec(|| {
                if setpgid(0, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
    let mut child = cmd.spawn()?;

    // Drain stderr concurrently on a helper thread so >64 KiB output cannot deadlock
    // on the OS pipe buffer; cap retained bytes to avoid OOM while still draining EOF.
    let stderr_handle = child.stderr.take().map(|mut err| {
        std::thread::spawn(move || {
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
            String::from_utf8_lossy(&captured).into_owned()
        })
    });

    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let buf = stderr_handle
                .and_then(|h| h.join().ok())
                .unwrap_or_default();
            let code = exit_status_code(status);
            return Ok((code, buf));
        }
        if start.elapsed() >= timeout {
            #[cfg(unix)]
            {
                extern "C" {
                    fn killpg(pgrp: i32, sig: i32) -> i32;
                }
                const SIGKILL: i32 = 9;
                let pgid = child.id() as i32;
                if pgid > 0 {
                    // SAFETY: `pgid` is the positive process-group leader PID created via `setpgid(0, 0)`.
                    let _ = unsafe { killpg(pgid, SIGKILL) };
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            if let Some(h) = stderr_handle {
                let _ = h.join();
            }
            return Ok((EXIT_TIMEOUT, "timed out".to_string()));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_all_run_tests_sh_exit_codes() {
        let normal = TestEntry {
            id: "0".into(),
            name: "ok".into(),
            expected: "".into(),
            expected_hex_text: "".into(),
        };
        assert!(evaluate_exit_status(&normal, 50, "").expect("ok"));
        assert!(!evaluate_exit_status(&normal, 51, "").expect("err"));
        assert!(!evaluate_exit_status(&normal, 124, "").expect("timeout"));
        assert!(!evaluate_exit_status(&normal, 132, "panicked: boom").expect("panic"));
        assert!(!evaluate_exit_status(&normal, 133, "").expect("stack"));

        let panic_test = TestEntry {
            id: "1".into(),
            name: "boom".into(),
            expected: "panics".into(),
            expected_hex_text: "626f6f6d".into(), // "boom"
        };
        assert!(!evaluate_exit_status(&panic_test, 50, "").expect("didn't panic"));
        assert!(evaluate_exit_status(&panic_test, 132, "panicked: boom").expect("matched"));
        assert!(!evaluate_exit_status(&panic_test, 132, "panicked: other").expect("mismatch"));
    }
}
