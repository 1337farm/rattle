//! Pure-Rust parity with `rattle/bazel/run_tests.sh` exit-code protocol.

use crate::error::{Error, Result};
use crate::proc_exec::{run_command, ProcOutcome};
use crate::scheduler::attach_linux_process_guardrails;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

pub const EXIT_OK: i32 = 50;
pub const EXIT_ERR: i32 = 51;
pub const EXIT_NO_SUCH_TEST: i32 = 52;
pub const EXIT_TIMEOUT: i32 = 124;
pub const EXIT_PANIC: i32 = 132;
pub const EXIT_STACK_OVERFLOW: i32 = 133;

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
/// Signal termination is checked separately from normal exit codes so e.g.
/// `SIGILL` (`128 + 4 = 132`) cannot masquerade as `EXIT_PANIC` (`132`).
pub fn evaluate_exit_status(entry: &TestEntry, code: i32, stderr: &str) -> Result<bool> {
    evaluate_process_status(entry, Some(code), None, stderr)
}

pub fn evaluate_process_status(
    entry: &TestEntry,
    code: Option<i32>,
    signal: Option<i32>,
    stderr: &str,
) -> Result<bool> {
    if signal.is_some() {
        return Ok(false);
    }
    match code {
        Some(EXIT_OK) => Ok(entry.expected.is_empty()),
        Some(EXIT_ERR) | Some(EXIT_TIMEOUT) | Some(EXIT_STACK_OVERFLOW) => Ok(false),
        Some(EXIT_PANIC) => {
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
/// and lazy `io_harness` retry strictly on normal exit code `52` (`NO_SUCH_TEST`).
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

    let res = exec_harness(plain_harness, &entry.id, test_tmpdir, timeout)?;
    if matches!(res, ExecResult::Exited { code: Some(EXIT_NO_SUCH_TEST), signal: None, .. }) {
        if let Some(io_bin) = io_harness {
            let io_res = exec_harness(io_bin, &entry.id, test_tmpdir, timeout)?;
            return finish_outcome(entry, io_res, true);
        }
    }
    finish_outcome(entry, res, false)
}

enum ExecResult {
    Exited {
        code: Option<i32>,
        signal: Option<i32>,
        stderr: String,
    },
    TimedOut,
}

fn finish_outcome(entry: &TestEntry, res: ExecResult, used_io_harness: bool) -> Result<TestOutcome> {
    match res {
        ExecResult::TimedOut => Ok(TestOutcome::Failed {
            exit_code: EXIT_TIMEOUT,
            reason: "timed out".to_string(),
        }),
        ExecResult::Exited {
            code,
            signal,
            stderr,
        } => {
            if evaluate_process_status(entry, code, signal, &stderr)? {
                Ok(TestOutcome::Passed { used_io_harness })
            } else {
                let exit_code = match (code, signal) {
                    (Some(c), None) => c,
                    (_, Some(s)) => 128 + s,
                    (None, None) => EXIT_ERR,
                };
                let reason = match signal {
                    Some(s) => format!("terminated by signal {s}"),
                    None => format_failure_reason(exit_code, entry),
                };
                Ok(TestOutcome::Failed { exit_code, reason })
            }
        }
    }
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

fn exec_harness(
    bin: &Path,
    test_id: &str,
    test_tmpdir: &Path,
    timeout: Duration,
) -> Result<ExecResult> {
    let mut cmd = Command::new(bin);
    cmd.arg(test_id).env("TEST_TMPDIR", test_tmpdir);
    attach_linux_process_guardrails(&mut cmd, None);
    match run_command(&mut cmd, Some(timeout), Duration::from_millis(5))? {
        ProcOutcome::Exited {
            code,
            signal,
            stderr,
        } => Ok(ExecResult::Exited {
            code,
            signal,
            stderr,
        }),
        ProcOutcome::TimedOut { .. } => Ok(ExecResult::TimedOut),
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

        // Signal termination (e.g. SIGILL = 4 -> 128 + 4 = 132) must NOT match EXIT_PANIC (132).
        let empty_panic = TestEntry {
            id: "2".into(),
            name: "any_panic".into(),
            expected: "panics".into(),
            expected_hex_text: "".into(),
        };
        assert!(evaluate_process_status(&empty_panic, Some(132), None, "").expect("normal panic"));
        assert!(!evaluate_process_status(&empty_panic, None, Some(4), "").expect("sigill rejected"));
    }
}
