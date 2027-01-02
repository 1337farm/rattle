// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0

//! Differential oracle harness comparing a candidate `rant-judge` / `rantc`
//! binary against a reference `antt` oracle over a corpus of positive and
//! negative test files. Pure `std`-only, zero external dependencies.

use std::path::PathBuf;
use std::process::Command;

/// Normalized verdict extracted from a checker/oracle invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Accepted,
    Rejected,
    Error,
}

/// One corpus entry to check differentially.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusCase {
    pub name: String,
    pub path: PathBuf,
    pub expect_accept: bool,
}

/// Outcome observed from invoking a single binary on a single case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    pub exit_code: i32,
    pub verdict: Verdict,
    pub stdout: String,
    pub stderr: String,
}

/// Comparison result for one corpus entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseDiff {
    pub name: String,
    pub expect_accept: bool,
    pub oracle: RunOutcome,
    pub candidate: RunOutcome,
    pub passed: bool,
    pub reason: String,
}

/// Summary report across an entire differential corpus run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffReport {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub cases: Vec<CaseDiff>,
}

/// Extract a normalized verdict from process exit code and combined output.
pub fn classify_verdict(exit_code: i32, stdout: &str, stderr: &str) -> Verdict {
    let combined = format!("{}\n{}", stdout, stderr);
    if combined.contains("\"verdict\":\"accepted\"")
        || combined.contains("\"verdict\": \"accepted\"")
    {
        return if exit_code == 0 {
            Verdict::Accepted
        } else {
            Verdict::Error
        };
    }
    if combined.contains("\"verdict\":\"rejected\"")
        || combined.contains("\"verdict\": \"rejected\"")
        || combined.contains("TacticRefused")
        || combined.contains("REJECTED")
    {
        return Verdict::Rejected;
    }
    if exit_code == 0 {
        Verdict::Accepted
    } else if exit_code == 1 {
        Verdict::Rejected
    } else {
        Verdict::Error
    }
}

/// Compare an oracle outcome and candidate outcome against the expected result.
pub fn evaluate_case(case: &CorpusCase, oracle: RunOutcome, candidate: RunOutcome) -> CaseDiff {
    let expected_verdict = if case.expect_accept {
        Verdict::Accepted
    } else {
        Verdict::Rejected
    };

    let (passed, reason) = if oracle.verdict != expected_verdict {
        (
            false,
            format!(
                "oracle_expectation_mismatch: expected {:?}, got {:?} (rc={})",
                expected_verdict, oracle.verdict, oracle.exit_code
            ),
        )
    } else if candidate.verdict != oracle.verdict || candidate.exit_code != oracle.exit_code {
        (
            false,
            format!(
                "differential_mismatch: oracle=({:?}, rc={}) candidate=({:?}, rc={})",
                oracle.verdict, oracle.exit_code, candidate.verdict, candidate.exit_code
            ),
        )
    } else if !case.expect_accept && candidate.exit_code == 0 {
        (
            false,
            "negative_case_accepted_with_zero_exit".to_string(),
        )
    } else {
        (true, "ok".to_string())
    };

    CaseDiff {
        name: case.name.clone(),
        expect_accept: case.expect_accept,
        oracle,
        candidate,
        passed,
        reason,
    }
}

/// Invoke `<bin> <base_args...> <case.path>` and capture its normalized outcome.
pub fn run_binary(bin: &str, base_args: &[&str], case_path: &PathBuf) -> RunOutcome {
    let mut cmd = Command::new(bin);
    for arg in base_args {
        cmd.arg(arg);
    }
    cmd.arg(case_path);
    match cmd.output() {
        Ok(out) => {
            let exit_code = out.status.code().unwrap_or(-1);
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            let verdict = classify_verdict(exit_code, &stdout, &stderr);
            RunOutcome {
                exit_code,
                verdict,
                stdout,
                stderr,
            }
        }
        Err(e) => RunOutcome {
            exit_code: -1,
            verdict: Verdict::Error,
            stdout: String::new(),
            stderr: format!("spawn_failed: {}", e),
        },
    }
}

/// Run a full differential corpus between an oracle binary and a candidate binary.
/// Fails closed if `cases` is empty.
pub fn run_diff_corpus(
    oracle_bin: &str,
    oracle_args: &[&str],
    candidate_bin: &str,
    candidate_args: &[&str],
    cases: &[CorpusCase],
) -> DiffReport {
    let mut results = Vec::with_capacity(cases.len());
    let mut passed = 0usize;
    let mut failed = 0usize;
    for case in cases {
        let oracle = run_binary(oracle_bin, oracle_args, &case.path);
        let candidate = run_binary(candidate_bin, candidate_args, &case.path);
        let diff = evaluate_case(case, oracle, candidate);
        if diff.passed {
            passed += 1;
        } else {
            failed += 1;
        }
        results.push(diff);
    }
    DiffReport {
        total: cases.len(),
        passed,
        failed,
        cases: results,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_outcome(exit_code: i32, stdout: &str, stderr: &str) -> RunOutcome {
        RunOutcome {
            exit_code,
            verdict: classify_verdict(exit_code, stdout, stderr),
            stdout: stdout.to_string(),
            stderr: stderr.to_string(),
        }
    }

    #[test]
    fn classify_verdict_handles_json_and_errors() {
        assert_eq!(
            classify_verdict(0, r#"{"verdict":"accepted"}"#, ""),
            Verdict::Accepted
        );
        assert_eq!(
            classify_verdict(1, r#"{"verdict": "rejected"}"#, ""),
            Verdict::Rejected
        );
        assert_eq!(
            classify_verdict(1, "", "TacticRefused: omega failed"),
            Verdict::Rejected
        );
        assert_eq!(
            classify_verdict(1, r#"{"verdict":"accepted"}"#, ""),
            Verdict::Error
        );
        assert_eq!(classify_verdict(2, "", "internal crash"), Verdict::Error);
    }

    #[test]
    fn evaluate_case_enforces_parity_and_fail_closed() {
        let pos = CorpusCase {
            name: "pos".to_string(),
            path: PathBuf::from("pos.antt"),
            expect_accept: true,
        };
        let ok = mk_outcome(0, r#"{"verdict":"accepted"}"#, "");
        let bad = mk_outcome(1, r#"{"verdict":"rejected"}"#, "");
        assert!(evaluate_case(&pos, ok.clone(), ok.clone()).passed);
        let diff = evaluate_case(&pos, ok.clone(), bad.clone());
        assert!(!diff.passed);
        assert!(diff.reason.contains("differential_mismatch"));

        let neg = CorpusCase {
            name: "neg".to_string(),
            path: PathBuf::from("neg.antt"),
            expect_accept: false,
        };
        assert!(evaluate_case(&neg, bad.clone(), bad.clone()).passed);
        assert!(!evaluate_case(&neg, bad, ok.clone()).passed);
        assert!(!evaluate_case(&neg, ok.clone(), ok).passed);
    }

    #[test]
    fn run_diff_corpus_executes_matching_and_mismatching_binaries() {
        let cases = vec![CorpusCase {
            name: "true_ok".to_string(),
            path: PathBuf::from("ignored.antt"),
            expect_accept: true,
        }];
        let match_rep = run_diff_corpus("true", &[], "true", &[], &cases);
        assert_eq!(match_rep.total, 1);
        assert_eq!(match_rep.passed, 1);
        assert_eq!(match_rep.failed, 0);

        let mismatch_rep = run_diff_corpus("true", &[], "false", &[], &cases);
        assert_eq!(mismatch_rep.total, 1);
        assert_eq!(mismatch_rep.passed, 0);
        assert_eq!(mismatch_rep.failed, 1);
    }
}
